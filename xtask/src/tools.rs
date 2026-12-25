//! Outils de CI installés depuis leur binaire officiel, à empreinte épinglée : les compiler
//! à chaque job coûterait plusieurs minutes.

use std::{env, fs, path::PathBuf, process::Command};

use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};

use crate::{check, output};

struct Tool {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
    /// Chemin du binaire dans l'archive.
    path: &'static str,
}

const TOOLS: [Tool; 3] = [
    Tool {
        name: "sccache",
        url: "https://github.com/mozilla/sccache/releases/download/v0.21.0/sccache-v0.21.0-x86_64-unknown-linux-musl.tar.gz",
        sha256: "178e37c0b0d48f8f95f72b6ea9e1f2c1327be93822dc98de36d25c851dc65c80",
        path: "sccache-v0.21.0-x86_64-unknown-linux-musl/sccache",
    },
    Tool {
        name: "cargo-audit",
        url: "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv0.23.0/cargo-audit-x86_64-unknown-linux-musl-v0.23.0.tgz",
        sha256: "4f01c74ed84b2dffd0b1d37012a62cdf2a92c96e25bdf8eec7fcc0d4d3eb7811",
        path: "cargo-audit-x86_64-unknown-linux-musl-v0.23.0/cargo-audit",
    },
    Tool {
        name: "cargo-xwin",
        url: "https://github.com/rust-cross/cargo-xwin/releases/download/v0.25.0/cargo-xwin-v0.25.0.x86_64-unknown-linux-musl.tar.gz",
        sha256: "0f09f9df77889309550cf868f38172b3adc103f6509078c1130c145fc3016a85",
        path: "cargo-xwin",
    },
];

/// Installe l'outil dans le dossier des binaires Cargo et rend son chemin.
pub fn install(name: &str) -> Result<PathBuf> {
    ensure!(
        cfg!(all(target_os = "linux", target_arch = "x86_64")),
        "binaires épinglés pour Linux x86_64 seulement"
    );
    let tool = TOOLS
        .iter()
        .find(|tool| tool.name == name)
        .with_context(|| format!("outil inconnu : {name}"))?;
    let work = env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
    fs::create_dir_all(&work)?;
    let archive = work.join("archive.tar.gz");
    check(
        Command::new("curl")
            .args(["--proto", "=https", "--tlsv1.2", "--retry", "3"])
            .args(["-fsSL", tool.url, "-o"])
            .arg(&archive),
    )?;
    let actual: String = Sha256::digest(fs::read(&archive)?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    ensure!(
        actual == tool.sha256,
        "{name} : empreinte SHA-256 inattendue ({actual})"
    );
    check(
        Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&work),
    )?;
    let installed = cargo_bin()?.join(name);
    // Un binaire en cours d'exécution se remplace, mais ne se réécrit pas.
    let _ = fs::remove_file(&installed);
    fs::copy(work.join(tool.path), &installed)?;
    fs::remove_dir_all(&work)?;
    println!("{}", output(Command::new(&installed).arg("--version"))?);
    Ok(installed)
}

fn cargo_bin() -> Result<PathBuf> {
    let home = match env::var_os("CARGO_HOME") {
        Some(home) => PathBuf::from(home),
        None => PathBuf::from(env::var_os("HOME").context("HOME absent")?).join(".cargo"),
    };
    let bin = home.join("bin");
    fs::create_dir_all(&bin)?;
    Ok(bin)
}
