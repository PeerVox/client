//! Commandes lancées à la main sur un poste de développement.

use std::process::Command;

use anyhow::{bail, ensure, Context, Result};

use crate::{check, output, repo_root};

const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";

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
