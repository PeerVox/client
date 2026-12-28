//! Outils du dépôt : `cargo xtask <commande>`.

#[cfg(target_os = "linux")]
mod appimage;
mod llvm;
mod local;
mod publish;
mod sccache;
mod sync;
mod tools;

use std::{path::PathBuf, process::Command};

use anyhow::{bail, Context, Result};

const USAGE: &str = "\
Usage : cargo xtask <commande>

CI
  sccache <espace>                     installe et démarre sccache (préfixe S3 de l'espace)
  cached [--dir D] -- <commande>       lance une commande ; reprise sans cache si sccache tombe
  install <outil>                      installe cargo-audit ou cargo-xwin (binaire épinglé)
  llvm-tools <dossier>                 expose les outils LLVM sans suffixe de version
  arch-appimage <AppImage>             complète et contrôle l'AppImage construite sur Arch
  voice-engine <AppImage>              vérifie que le moteur vocal embarqué démarre
  sign <artefact> <plateforme>         signe un artefact pour la mise à jour intégrée
  publish <tag> <fichiers> <signatures> publie la release GitHub et son manifeste

Local
  sync-upstream [--dry-run] [REF]      reporte les changements client de PeerVox/PeerVox
  build-windows                        construit les paquets Windows (sous Windows)
  build-macos                          construit l'application macOS (sur un Mac)
  integration-test                     teste contre l'instance réelle configurée";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["sccache", scope] => sccache::start(scope),
        ["cached", "--dir", dir, "--", command @ ..] => sccache::run(dir, command),
        ["cached", "--", command @ ..] => sccache::run(".", command),
        ["install", tool] => tools::install(tool).map(drop),
        ["llvm-tools", dir] => llvm::link_tools(dir.as_ref()),
        #[cfg(target_os = "linux")]
        ["arch-appimage", image] => appimage::finish_arch(image.as_ref()),
        #[cfg(target_os = "linux")]
        ["voice-engine", image] => appimage::check_voice(image.as_ref()),
        ["sign", artifact, platform] => publish::sign(artifact.as_ref(), platform),
        ["publish", tag, assets, signatures] => {
            publish::publish(tag, assets.as_ref(), signatures.as_ref())
        }
        ["sync-upstream", rest @ ..] => sync::run(rest),
        ["build-windows"] => local::build_windows(),
        ["build-macos"] => local::build_macos(),
        ["integration-test"] => local::integration_test(),
        _ => bail!("{USAGE}"),
    }
}

/// Racine du dépôt contenant le dossier courant : le binaire peut être installé ailleurs.
fn repo_root() -> Result<PathBuf> {
    Ok(output(Command::new("git").args(["rev-parse", "--show-toplevel"]))?.into())
}

/// Lance la commande et échoue si elle échoue.
fn check(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("lancement de {:?}", command.get_program()))?;
    if !status.success() {
        bail!("{:?} a échoué ({status})", command.get_program());
    }
    Ok(())
}

/// Sortie standard de la commande, sans les blancs de fin.
fn output(command: &mut Command) -> Result<String> {
    let out = command
        .stderr(std::process::Stdio::inherit())
        .output()
        .with_context(|| format!("lancement de {:?}", command.get_program()))?;
    if !out.status.success() {
        bail!("{:?} a échoué ({})", command.get_program(), out.status);
    }
    Ok(String::from_utf8(out.stdout)?.trim_end().to_owned())
}
