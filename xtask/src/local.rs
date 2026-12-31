//! Commandes lancées à la main sur un poste de développement.

use std::{path::Path, process::Command};

use anyhow::{bail, ensure, Context, Result};

use crate::{check, output, repo_root};

const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";
// Mêmes versions que .github/workflows/release.yml.
const PNPM: &str = "pnpm@10.34.3";
const TAURI_CLI: &str = "@tauri-apps/cli@2.13.1";

pub fn build_windows() -> Result<()> {
    ensure!(
        cfg!(windows),
        "Cette commande doit être exécutée sous Windows x64."
    );
    for (tool, hint) in [
        ("rustup", "Installer rustup."),
        ("node", "Installer Node.js LTS."),
        (
            "cl.exe",
            "Ouvrir un terminal Visual Studio Build Tools (charge de travail C++ Desktop).",
        ),
    ] {
        let found = Command::new("where.exe").arg(tool).output()?.status;
        ensure!(found.success(), "Prérequis absent : {tool}. {hint}");
    }
    let targets = output(Command::new("rustup").args(["target", "list", "--installed"]))?;
    if !targets.lines().any(|line| line == WINDOWS_TARGET) {
        bail!("Cible Rust absente : exécuter rustup target add {WINDOWS_TARGET}");
    }
    let tauri = repo_root()?.join("src-tauri");
    check(
        Command::new("cargo")
            .args(["tauri", "--version"])
            .current_dir(&tauri),
    )
    .context("cargo-tauri absent : cargo install tauri-cli --version '^2'")?;
    check(
        Command::new("cargo")
            .args(["tauri", "build", "--target", WINDOWS_TARGET])
            .current_dir(&tauri),
    )?;
    println!("Paquets : src-tauri/target/{WINDOWS_TARGET}/release/bundle");
    Ok(())
}

/// Moteur vocal, interface, puis application : tout ce qu'il faut sur le Mac qui compile.
pub fn build_macos() -> Result<()> {
    ensure!(
        cfg!(target_os = "macos"),
        "Cette commande doit être exécutée sur un Mac."
    );
    let gst = Path::new("/Library/Frameworks/GStreamer.framework/Versions/1.0");
    let pkg_config = gst.join("bin/pkg-config");
    let node = Command::new("node").arg("--version").output();
    ensure!(
        node.is_ok_and(|out| out.status.success()),
        "Prérequis absent. Installer Node.js 22."
    );
    ensure!(pkg_config.is_file(), "SDK GStreamer officiel absent : installer les paquets runtime et de développement 1.28.10.");
    check(Command::new(&pkg_config).arg("--version"))?;
    check(Command::new(&pkg_config).args(["--exists", "gstreamer-app-1.0", "gstreamer-video-1.0"]))
        .context("SDK GStreamer officiel incomplet")?;
    let root = repo_root()?;
    let (engine, shell) = (root.join("voice-engine"), root.join("src-tauri"));
    if !engine.join("sdk").exists() {
        check(Command::new("bash").arg(engine.join("sdk.sh")))?;
    }
    check(
        Command::new("cargo")
            .args(["build", "--release", "--locked"])
            .env("PKG_CONFIG", &pkg_config)
            .env("PKG_CONFIG_PATH", gst.join("lib/pkgconfig"))
            .current_dir(&engine),
    )
    .context("moteur vocal")?;
    // Tauri cherche le programme livré avec l'application sous le nom de sa cible.
    let binaries = shell.join("binaries");
    std::fs::create_dir_all(&binaries)?;
    std::fs::copy(
        engine.join("target/release/peervox-voice"),
        binaries.join(format!(
            "peervox-voice-{}-apple-darwin",
            std::env::consts::ARCH
        )),
    )
    .context("copie du moteur vocal")?;
    for step in [&["install", "--frozen-lockfile"][..], &["build"]] {
        check(
            Command::new("npx")
                .args(["--yes", PNPM, "--dir", "frontend"])
                .args(step)
                .current_dir(&root),
        )
        .context("interface")?;
    }
    check(
        Command::new("npx")
            .args(["--yes", TAURI_CLI, "build", "--bundles", "app", "--config"])
            .arg(r#"{"build":{"beforeBuildCommand":null},"bundle":{"externalBin":["binaries/peervox-voice"]}}"#)
            .current_dir(&shell),
    )?;
    bundle_gstreamer_macos(&root)?;
    println!("Application : src-tauri/target/release/bundle/macos/PeerVox.app");
    Ok(())
}

/// Copie le framework officiel dans l'app et relocalise ses install names.
fn bundle_gstreamer_macos(root: &Path) -> Result<()> {
    ensure!(
        cfg!(target_os = "macos"),
        "Le framework GStreamer macOS ne peut être empaqueté que sur macOS."
    );
    let source = Path::new("/Library/Frameworks/GStreamer.framework");
    let version = source.join("Versions/1.0");
    ensure!(
        version.is_dir(),
        "Framework GStreamer officiel absent : {}",
        source.display()
    );

    let app = root.join("src-tauri/target/release/bundle/macos/PeerVox.app");
    let contents = app.join("Contents");
    let engine = contents.join("MacOS/peervox-voice");
    ensure!(
        engine.is_file(),
        "Moteur vocal absent : {}",
        engine.display()
    );
    let destination = contents.join("Frameworks/GStreamer.framework");
    std::fs::create_dir_all(destination.parent().unwrap())?;
    check(Command::new("ditto").arg(source).arg(&destination))
        .context("copie du framework GStreamer officiel")?;

    // codesign refuse à la racine d'un framework tout ce qui n'est pas `Versions` ou un lien
    // standard (« unsealed contents present in the root directory ») : le framework officiel y
    // ajoute des raccourcis (Commands, Libraries…), inutiles à l'application.
    for entry in std::fs::read_dir(&destination)? {
        let entry = entry?;
        let name = entry.file_name();
        if ["Versions", "GStreamer", "Resources", "Headers"]
            .iter()
            .any(|keep| name == *keep)
        {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        }
        .with_context(|| format!("retrait de {}", path.display()))?;
    }

    let bundled_version = destination.join("Versions/1.0");
    // Assistant de l'horloge réseau PTP : inutile au moteur, et son en-tête Mach-O n'a pas
    // la place des nouveaux chemins (install_name_tool refuse de le relocaliser).
    let ptp_helper = bundled_version.join("libexec/gstreamer-1.0/gst-ptp-helper");
    if ptp_helper.exists() {
        std::fs::remove_file(&ptp_helper).context("retrait de gst-ptp-helper")?;
    }
    // Plugins GTK (gtksink, gtk4paintablesink…) : inutiles au moteur, et GTK 3 et GTK 4 chargés
    // ensemble dans un processus y dupliquent des classes Objective-C. Le contrôle CI les refuse.
    let plugins = bundled_version.join("lib/gstreamer-1.0");
    for entry in std::fs::read_dir(&plugins)? {
        let path = entry?.path();
        let gtk = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.to_ascii_lowercase().starts_with("libgstgtk"));
        if gtk {
            std::fs::remove_file(&path)
                .with_context(|| format!("retrait de {}", path.display()))?;
        }
    }
    let mut binaries = Vec::new();
    collect_macho_candidates(&bundled_version, &mut binaries)?;
    for binary in &binaries {
        thin_to_host_arch(binary)?;
    }
    binaries.push(engine.clone());
    for binary in binaries {
        relocate_gstreamer_binary(&binary, &bundled_version, &engine)?;
    }
    Ok(())
}

/// Le framework officiel est universel (x86_64 + arm64) ; l'application, elle, ne vise que
/// l'architecture du Mac de build : seule cette tranche est gardée, ce qui allège le bundle.
fn thin_to_host_arch(binary: &Path) -> Result<()> {
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    let path = binary.to_str().context("chemin non UTF-8")?;
    let archs = Command::new("lipo").args(["-archs", path]).output()?;
    ensure!(archs.status.success(), "lipo -archs {path}");
    let archs = String::from_utf8_lossy(&archs.stdout);
    if archs.split_whitespace().count() < 2 {
        return Ok(());
    }
    ensure!(
        archs.split_whitespace().any(|a| a == arch),
        "{path} : architecture {arch} absente ({})",
        archs.trim()
    );
    let thin = std::path::PathBuf::from(format!("{path}.thin"));
    check(
        Command::new("lipo")
            .args([path, "-thin", arch, "-output"])
            .arg(&thin),
    )
    .with_context(|| format!("lipo -thin {path}"))?;
    std::fs::set_permissions(&thin, std::fs::metadata(binary)?.permissions())?;
    std::fs::rename(&thin, binary).with_context(|| format!("remplacement de {path}"))?;
    Ok(())
}

fn collect_macho_candidates(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ty = entry.file_type()?;
        if ty.is_dir() {
            collect_macho_candidates(&path, out)?;
        } else if ty.is_file() {
            // Bibliothèques statiques : seulement pour l'édition de liens, jamais chargées par
            // l'application. `file` les décrit « Mach-O universal » (archives par architecture),
            // mais install_name_tool les refuse : retirées du bundle, qui s'en trouve allégé.
            if path.extension().is_some_and(|ext| ext == "a") {
                std::fs::remove_file(&path)
                    .with_context(|| format!("retrait de {}", path.display()))?;
            } else if is_macho(&path)? {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn is_macho(path: &Path) -> Result<bool> {
    let output = Command::new("file")
        .args(["-b", path.to_str().context("chemin non UTF-8")?])
        .output()?;
    Ok(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("Mach-O"))
}

fn relocate_gstreamer_binary(binary: &Path, version: &Path, engine: &Path) -> Result<()> {
    let version = version.canonicalize()?;
    let source_prefix = "/Library/Frameworks/GStreamer.framework/";
    let path = binary.display().to_string();
    let engine_rpath = "@loader_path/../Frameworks/GStreamer.framework/Versions/1.0";
    let framework_rpath = if binary == engine {
        engine_rpath.to_owned()
    } else {
        let parent = binary.parent().context("binaire GStreamer sans parent")?;
        let parent = parent.canonicalize()?;
        let relative = parent
            .strip_prefix(&version)
            .context("chemin hors framework GStreamer")?;
        let depth = relative.components().count();
        if depth == 0 {
            "@loader_path".to_owned()
        } else {
            format!("@loader_path/{}", vec![".."; depth].join("/"))
        }
    };

    let is_dylib = binary
        .extension()
        .is_some_and(|ext| ext == "dylib" || ext == "so")
        || binary.file_name().is_some_and(|name| name == "GStreamer");
    if is_dylib {
        let dylib_id = output(Command::new("otool").args(["-D", &path]))?;
        if let Some(old) = dylib_id.lines().skip(1).map(str::trim).find(|id| {
            id.starts_with(source_prefix)
                && (id.contains("/Versions/1.0/") || id.contains("/Versions/Current/"))
        }) {
            let suffix = old
                .split_once("/Versions/")
                .and_then(|(_, versioned)| versioned.split_once('/'))
                .map(|(_, suffix)| suffix)
                .context("install name GStreamer invalide")?;
            check(Command::new("install_name_tool").args([
                "-id",
                &format!("@rpath/{suffix}"),
                &path,
            ]))
            .with_context(|| format!("relocalisation de l'identifiant {old} dans {path}"))?;
        }
    }

    let dependencies = output(Command::new("otool").args(["-L", &path]))?;
    for line in dependencies.lines().skip(1) {
        let Some(old) = line.split_whitespace().next() else {
            continue;
        };
        let Some(suffix) = framework_suffix(old, source_prefix) else {
            if old.starts_with("/opt/homebrew/") || old.starts_with("/usr/local/") {
                bail!(
                    "Le binaire {} dépend encore de Homebrew : {old}",
                    binary.display()
                );
            }
            continue;
        };
        check(Command::new("install_name_tool").args([
            "-change",
            old,
            &format!("@rpath/{suffix}"),
            &path,
        ]))
        .with_context(|| format!("relocalisation de {old} dans {path}"))?;
    }

    let rpaths = [framework_rpath.clone(), format!("{framework_rpath}/lib")];
    let load_commands = output(Command::new("otool").args(["-l", &path]))?;
    let mut existing_rpaths = Vec::new();
    let mut lines = load_commands.lines();
    while let Some(line) = lines.next() {
        if line.trim() == "cmd LC_RPATH" {
            let _ = lines.next(); // cmdsize
            if let Some(path_line) = lines.next() {
                if let Some(old) = path_line.trim().strip_prefix("path ") {
                    existing_rpaths.push(old.split_whitespace().next().unwrap_or(old));
                }
            }
        }
    }
    for old in existing_rpaths {
        if old.starts_with("/opt/homebrew/") || old.starts_with("/usr/local/") {
            bail!(
                "Le binaire {} conserve un LC_RPATH Homebrew : {old}",
                binary.display()
            );
        }
        if old.starts_with("/Library/Frameworks/GStreamer.framework/") {
            check(Command::new("install_name_tool").args(["-delete_rpath", old, &path]))?;
        }
    }
    let load_commands = output(Command::new("otool").args(["-l", &path]))?;
    for rpath in rpaths {
        if !load_commands.lines().any(|line| {
            line.trim()
                .strip_prefix("path ")
                .is_some_and(|existing| existing.split_whitespace().next() == Some(rpath.as_str()))
        }) {
            check(Command::new("install_name_tool").args(["-add_rpath", &rpath, &path]))
                .with_context(|| format!("ajout du chemin runtime à {path}"))?;
        }
    }
    Ok(())
}

fn framework_suffix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    let versioned = path.strip_prefix(prefix)?.strip_prefix("Versions/")?;
    let (_, suffix) = versioned.split_once('/')?;
    Some(suffix)
}

pub fn integration_test() -> Result<()> {
    println!("Test réel contre l'instance configurée (aucun identifiant affiché).");
    // Le test lit lui-même ~/.config/backspace-clientrs/test.env.
    check(
        Command::new("cargo")
            .args(["test", "-p", "peervox-app", "--test", "real_instance"])
            .args(["--", "--ignored", "--nocapture"])
            .current_dir(repo_root()?),
    )
}
