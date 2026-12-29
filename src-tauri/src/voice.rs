//! Moteur vocal natif (Linux, macOS) : lance `peervox-voice`, livré à côté de l'application, et
//! donne son adresse locale à l'interface. Sans lui, elle garde les appels de la WebView.
//!
//! `PEERVOX_VOICE_ENGINE=off` force ce repli ; un chemin désigne un autre moteur.
use std::sync::Mutex;

use tauri::{AppHandle, State};

#[derive(Default)]
pub struct VoiceEngine(#[allow(dead_code)] Mutex<Option<Running>>);

pub struct Running {
    /// Garde son entrée standard ouverte : le moteur s'arrête avec l'application.
    #[allow(dead_code)]
    child: std::process::Child,
    #[allow(dead_code)]
    url: String,
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[tauri::command(async)]
pub fn voice_engine(_app: AppHandle, _engine: State<'_, VoiceEngine>) -> Result<String, String> {
    Err("moteur vocal réservé à Linux et macOS".into())
}

/// Démarre le moteur au besoin et rend son adresse, clé comprise.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[tauri::command(async)]
pub fn voice_engine(app: AppHandle, engine: State<'_, VoiceEngine>) -> Result<String, String> {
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
    }

    #[derive(serde::Deserialize)]
    struct Address {
        port: u16,
        key: String,
    }

    pub fn start(
        program: &Path,
        #[cfg(target_os = "macos")] gst: GStreamerPaths,
    ) -> Result<(Running, ChildStderr), String> {
        let mut command = Command::new(program);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Le correctif de `gst_fix` ne vise que le processus web.
            .env_remove("GST_TRACERS")
            .env_remove("BSMIDFIX_LOG");
        #[cfg(target_os = "macos")]
        command
            .env_remove("DYLD_LIBRARY_PATH")
            .env_remove("DYLD_FRAMEWORK_PATH")
            .env_remove("DYLD_FALLBACK_LIBRARY_PATH")
            .env("GST_PLUGIN_PATH", &gst.plugins)
            .env("GST_PLUGIN_SYSTEM_PATH", &gst.plugins)
            .env("GST_PLUGIN_SYSTEM_PATH_1_0", &gst.plugins)
            .env("GST_PLUGIN_PATH_1_0", &gst.plugins)
            .env("GST_PLUGIN_SCANNER", &gst.scanner)
            .env("GST_REGISTRY", &gst.registry)
            .env("GIO_EXTRA_MODULES", &gst.gio_modules);
        let mut child = command
            .spawn()
            .map_err(|e| format!("{} : {e}", program.display()))?;
        let (Some(output), Some(errors)) = (child.stdout.take(), child.stderr.take()) else {
            return Err("sorties du moteur absentes".into());
        };
        let mut line = String::new();
        let read = BufReader::new(output).read_line(&mut line);
        let address = read
            .map_err(|e| e.to_string())
            .and_then(|_| serde_json::from_str::<Address>(&line).map_err(|e| e.to_string()));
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

        /// `start` reçoit en plus les chemins GStreamer sous macOS ; sans effet sur ces scripts.
        #[cfg(target_os = "macos")]
        fn launch(program: &Path) -> Result<(Running, ChildStderr), String> {
            start(
                program,
                GStreamerPaths {
                    plugins: std::path::PathBuf::new(),
                    scanner: std::path::PathBuf::new(),
                    gio_modules: std::path::PathBuf::new(),
                    registry: std::path::PathBuf::new(),
                },
            )
        }

        #[cfg(not(target_os = "macos"))]
        fn launch(program: &Path) -> Result<(Running, ChildStderr), String> {
            start(program)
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
    }
}
