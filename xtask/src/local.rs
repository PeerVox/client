//! Commandes lancées à la main sur un poste de développement.

use std::process::Command;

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
    for (tool, args, hint) in [
        ("node", &["--version"][..], "Installer Node.js 22."),
        ("pkg-config", &["--version"], "brew install pkgconf"),
        (
            "pkg-config",
            &["--exists", "gstreamer-app-1.0", "gstreamer-video-1.0"],
            "brew install gstreamer",
        ),
    ] {
        let found = Command::new(tool).args(args).output();
        ensure!(
            found.is_ok_and(|out| out.status.success()),
            "Prérequis absent. {hint}"
        );
    }
    let root = repo_root()?;
    let (engine, shell) = (root.join("voice-engine"), root.join("src-tauri"));
    if !engine.join("sdk").exists() {
        check(Command::new("bash").arg(engine.join("sdk.sh")))?;
    }
    check(
        Command::new("cargo")
            .args(["build", "--release", "--locked"])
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
    println!("Application : src-tauri/target/release/bundle/macos/PeerVox.app");
    Ok(())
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
