//! Outils LLVM requis par cargo-xwin et aws-lc-sys, sous leur nom non versionné :
//! Debian et Ubuntu ne fournissent que `clang-cl-14`, `llvm-ar-14`, etc.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

const TOOLS: [&str; 5] = ["lld-link", "llvm-ar", "llvm-lib", "llvm-rc", "nasm"];

pub fn link_tools(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    for tool in TOOLS {
        let source = find(tool).with_context(|| format!("Outil manquant : {tool}"))?;
        link(&source, &dir.join(tool))?;
    }
    // clang-cl : même binaire que clang, qui bascule en mode cl selon argv[0].
    let clang = find("clang-cl")
        .or_else(|| find("clang"))
        .context("Outil manquant : clang")?;
    link(&clang, &dir.join("clang-cl"))
}

fn find(name: &str) -> Option<PathBuf> {
    let in_path = env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file());
    in_path
        .or_else(|| newest("/usr/lib", "llvm-", |dir| dir.join("bin").join(name)))
        .or_else(|| newest("/usr/bin", &format!("{name}-"), |path| path))
}

/// Entrée `<préfixe><version>` la plus récente dont le chemin dérivé existe.
fn newest(dir: &str, prefix: &str, path: impl Fn(PathBuf) -> PathBuf) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version: u32 = name.strip_prefix(prefix)?.parse().ok()?;
            let path = path(entry.path());
            path.is_file().then_some((version, path))
        })
        .max()
        .map(|(_, path)| path)
}

#[cfg(unix)]
fn link(source: &Path, target: &Path) -> Result<()> {
    if source == target {
        return Ok(()); // dossier déjà dans le PATH
    }
    let _ = fs::remove_file(target);
    std::os::unix::fs::symlink(source, target)
        .with_context(|| format!("lien {}", target.display()))?;
    println!("{} -> {}", target.display(), source.display());
    Ok(())
}

#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> Result<()> {
    anyhow::bail!("llvm-tools ne sert qu'à la compilation croisée depuis Linux")
}
