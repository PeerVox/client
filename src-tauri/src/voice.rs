//! Moteur vocal natif (Linux, macOS) : lance `peervox-voice`, livré à côté de l'application, et
//! donne son adresse locale à l'interface. Sans lui, elle garde les appels de la WebView.
//!
//! `PEERVOX_VOICE_ENGINE=off` force ce repli ; un chemin désigne un autre moteur.
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub struct VoiceEngine(#[allow(dead_code)] Mutex<Option<Running>>);

pub struct Running {
    /// Garde son entrée standard ouverte : le moteur s'arrête avec l'application.
    #[allow(dead_code)]
    child: std::process::Child,
    #[allow(dead_code)]
    url: String,
}

/// Démarre le moteur au besoin et rend son adresse, clé comprise.
///
/// Le démarrage attend l'annonce du moteur (jusqu'à 60 s au premier scan des plugins
/// GStreamer) : il tourne dans le pool bloquant. Une fonction synchrone marquée
/// `command(async)` bloquerait un thread du runtime async, partagé par toutes les commandes.
#[tauri::command]
pub async fn voice_engine(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || start_or_reuse(app.clone(), app.state()))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn start_or_reuse(_app: AppHandle, _engine: State<'_, VoiceEngine>) -> Result<String, String> {
    Err("moteur vocal réservé à Linux et macOS".into())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn start_or_reuse(app: AppHandle, engine: State<'_, VoiceEngine>) -> Result<String, String> {
    let mut running = engine.0.lock().map_err(|e| e.to_string())?;
    if let Some(current) = running.as_mut() {
        if matches!(current.child.try_wait(), Ok(None)) {
            return Ok(current.url.clone());
        }
    }
    let program = match std::env::var("PEERVOX_VOICE_ENGINE") {
        Ok(choice) if choice == "off" => return Err("moteur vocal désactivé".into()),
        Ok(path) => path.into(),
        Err(_) => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("peervox-voice"),
    };
    #[cfg(target_os = "macos")]
    let (started, errors) = unix::start(&program, unix::GStreamerPaths::for_app(&app)?)?;
    #[cfg(target_os = "linux")]
    let (started, errors) = unix::start(&program)?;
    let url = started.url.clone();
    *running = Some(started);
    std::thread::spawn(move || unix::keep_errors(&app, errors));
    Ok(url)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix {
    use std::io::{BufRead, BufReader};
    use std::path::Path;
    use std::process::{ChildStderr, Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use super::Running;
    #[cfg(target_os = "macos")]
    use tauri::Manager;

    #[cfg(target_os = "macos")]
    pub struct GStreamerPaths {
        plugins: std::path::PathBuf,
        scanner: std::path::PathBuf,
        gio_modules: std::path::PathBuf,
        registry: std::path::PathBuf,
    }

    #[cfg(target_os = "macos")]
    impl GStreamerPaths {
        pub fn for_app(app: &tauri::AppHandle) -> Result<Self, String> {
            let executable = std::env::current_exe().map_err(|error| error.to_string())?;
            let contents = executable
                .parent()
                .and_then(std::path::Path::parent)
                .ok_or_else(|| "dossier Contents de l'application introuvable".to_owned())?;
            let version = contents.join("Frameworks/GStreamer.framework/Versions/Current");
            let plugins = version.join("lib/gstreamer-1.0");
            let scanner = version.join("libexec/gstreamer-1.0/gst-plugin-scanner");
            let gio_modules = version.join("lib/gio/modules");
            for path in [&plugins, &scanner, &gio_modules] {
                if !path.exists() {
                    return Err(format!(
                        "ressource GStreamer embarquée absente : {}",
                        path.display()
                    ));
                }
            }
            let registry_dir = app
                .path()
                .app_cache_dir()
                .map_err(|error| error.to_string())?
                .join("gstreamer");
            std::fs::create_dir_all(&registry_dir).map_err(|error| error.to_string())?;
            Ok(Self {
                plugins,
                scanner,
                gio_modules,
                registry: registry_dir.join("registry.bin"),
            })
        }

        /// GStreamer embarqué seulement : ni Homebrew ni `DYLD_*` hérités.
        fn apply(&self, command: &mut Command) {
            command
                .env_remove("DYLD_LIBRARY_PATH")
                .env_remove("DYLD_FRAMEWORK_PATH")
                .env_remove("DYLD_FALLBACK_LIBRARY_PATH")
                .env("GST_PLUGIN_PATH", &self.plugins)
                .env("GST_PLUGIN_SYSTEM_PATH", &self.plugins)
                .env("GST_PLUGIN_SYSTEM_PATH_1_0", &self.plugins)
                .env("GST_PLUGIN_PATH_1_0", &self.plugins)
                .env("GST_PLUGIN_SCANNER", &self.scanner)
                .env("GST_REGISTRY", &self.registry)
                .env("GIO_EXTRA_MODULES", &self.gio_modules);
        }
    }

    /// Un moteur qui n'annonce pas son adresse à temps est arrêté, au lieu d'attendre (et de
    /// garder le verrou) indéfiniment. Large : le moteur n'annonce son adresse qu'après
    /// `gst::init`, dont le premier scan des plugins peut durer plusieurs dizaines de secondes
    /// (premier lancement, GStreamer mis à jour) ; l'interface, elle, repasse par la WebView
    /// au bout de 10 s sans attendre ce délai.
    const START_TIMEOUT: Duration = Duration::from_secs(60);

    #[derive(serde::Deserialize)]
    struct Address {
        port: u16,
        key: String,
    }

    #[cfg(target_os = "macos")]
    pub fn start(program: &Path, gst: GStreamerPaths) -> Result<(Running, ChildStderr), String> {
        start_within(program, |command| gst.apply(command), START_TIMEOUT)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start(program: &Path) -> Result<(Running, ChildStderr), String> {
        start_within(program, |_| {}, START_TIMEOUT)
    }

    /// `configure` ajoute ce qui est propre à l'OS (chemins GStreamer embarqués sous macOS).
    fn start_within(
        program: &Path,
        configure: impl FnOnce(&mut Command),
        timeout: Duration,
    ) -> Result<(Running, ChildStderr), String> {
        let mut command = Command::new(program);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Le correctif de `gst_fix` ne vise que le processus web.
            .env_remove("GST_TRACERS")
            .env_remove("BSMIDFIX_LOG");
        configure(&mut command);
        let mut child = command
            .spawn()
            .map_err(|e| format!("{} : {e}", program.display()))?;
        let (Some(output), Some(errors)) = (child.stdout.take(), child.stderr.take()) else {
            return Err("sorties du moteur absentes".into());
        };
        // Lecture dans un thread : `read_line` n'a pas de délai. Le thread se termine de
        // lui-même quand le moteur, tué au-delà du délai, ferme sa sortie.
        let (sent, received) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let read = BufReader::new(output).read_line(&mut line).map(|_| line);
            let _ = sent.send(read);
        });
        let address = match received.recv_timeout(timeout) {
            Ok(read) => read
                .map_err(|e| e.to_string())
                .and_then(|line| serde_json::from_str::<Address>(&line).map_err(|e| e.to_string())),
            Err(_) => Err(format!("aucune adresse après {} s", timeout.as_secs())),
        };
        match address {
            Ok(Address { port, key }) => {
                let url = format!("ws://127.0.0.1:{port}/{key}");
                Ok((Running { child, url }, errors))
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(format!("démarrage du moteur vocal : {error}"))
            }
        }
    }

    /// Recopie les messages du moteur dans le journal de diagnostic et le terminal.
    pub fn keep_errors(app: &tauri::AppHandle, errors: ChildStderr) {
        for line in BufReader::new(errors).lines().map_while(Result::ok) {
            eprintln!("{line}");
            crate::diagnostics::record(app, "voice-engine", &line);
        }
    }

    #[cfg(test)]
    mod tests {
        use std::os::unix::fs::PermissionsExt;

        use super::*;

        fn script(name: &str, body: &str) -> std::path::PathBuf {
            let path = std::env::temp_dir().join(format!("pv-voice-{}-{name}", std::process::id()));
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        /// Même chemin que `start` sur tous les OS, sans configuration propre à l'OS.
        fn launch(program: &Path) -> Result<(Running, ChildStderr), String> {
            start_within(program, |_| {}, START_TIMEOUT)
        }

        #[test]
        fn lit_l_adresse_puis_arrete_le_moteur_avec_son_entree() {
            let program = script("ok", r#"echo '{"port":4242,"key":"abc"}'; cat >/dev/null"#);
            let (mut running, _errors) = launch(&program).unwrap();
            assert_eq!(running.url, "ws://127.0.0.1:4242/abc");
            assert!(running.child.try_wait().unwrap().is_none());
            drop(running.child.stdin.take());
            assert!(running.child.wait().unwrap().success());
            std::fs::remove_file(program).unwrap();
        }

        #[test]
        fn signale_un_moteur_absent_ou_muet() {
            assert!(launch(Path::new("/nulle/part/peervox-voice")).is_err());
            let program = script("muet", "exit 3");
            assert!(launch(&program).is_err());
            std::fs::remove_file(program).unwrap();
        }

        #[test]
        fn arrete_un_moteur_qui_ne_repond_pas() {
            let program = script("bloque", "exec sleep 30");
            let started = std::time::Instant::now();
            let error = start_within(&program, |_| {}, Duration::from_millis(300))
                .err()
                .unwrap();
            assert!(error.contains("aucune adresse"), "{error}");
            assert!(started.elapsed() < Duration::from_secs(5));
            std::fs::remove_file(program).unwrap();
        }
    }
}
