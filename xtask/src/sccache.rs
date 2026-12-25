//! Cache de compilation partagé. Il accélère les jobs mais n'en bloque jamais un :
//! toute panne ramène à un cache local, puis à une compilation directe.

use std::{
    env,
    fs::OpenOptions,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, ExitStatus, Stdio},
};

use anyhow::{bail, Context, Result};

use crate::{check, tools};

/// Variables du cache distant, vidées quand on se replie sur le cache local.
const REMOTE_VARS: [&str; 3] = [
    "SCCACHE_BUCKET",
    "SCCACHE_ENDPOINT",
    "SCCACHE_S3_KEY_PREFIX",
];

/// Messages propres à sccache : seuls eux justifient de relancer une commande.
const FAILURE_MARKERS: [&str; 5] = [
    "sccache: error",
    "sccache: encountered fatal error",
    "sccache: caused by",
    "sccache rustc -vV",
    "could not execute process `sccache",
];

pub fn start(scope: &str) -> Result<()> {
    let sccache = match tools::install("sccache") {
        Ok(path) => path,
        Err(error) => {
            println!("::warning::sccache indisponible, compilation sans cache : {error:#}");
            return Ok(());
        }
    };

    // Pas de hash de Cargo.lock dans le préfixe : sccache distingue déjà les entrées par
    // contenu, et le préfixe viderait le cache à chaque montée de dépendance.
    let prefix = format!("peervox-client/{scope}/");
    let has_secrets = [
        "AWS_ACCESS_KEY_ID",
        "AWS_SECRET_ACCESS_KEY",
        "SCCACHE_BUCKET",
    ]
    .iter()
    .all(|name| env::var(name).is_ok_and(|value| !value.is_empty()));

    let remote = has_secrets
        && start_server(&sccache, |command| {
            command.env("SCCACHE_S3_KEY_PREFIX", &prefix);
        });
    if remote {
        export("SCCACHE_S3_KEY_PREFIX", &prefix)?;
    } else {
        println!("Cache distant indisponible : cache local.");
        for name in REMOTE_VARS {
            export(name, "")?;
        }
        if !start_server(&sccache, without_remote) {
            println!("::warning::sccache ne démarre pas, compilation sans cache");
            return Ok(());
        }
    }
    println!(
        "sccache : cache {}",
        if remote { "distant" } else { "local" }
    );
    export("RUSTC_WRAPPER", "sccache")
}

/// Lance `command` dans `dir`. Un échec n'est rejoué, sans cache, que si sccache en est la
/// cause : un test ou un lint en échec sort tout de suite.
pub fn run(dir: &str, command: &[&str]) -> Result<()> {
    let [program, args @ ..] = command else {
        bail!("commande absente après --");
    };
    let mut first = Command::new(program);
    first.args(args).current_dir(dir);
    let (status, cache_failure) = run_watched(&mut first)?;
    if status.success() {
        return Ok(());
    }
    if !cache_failure || env::var("RUSTC_WRAPPER").map_or(true, |value| value.is_empty()) {
        bail!("{program} a échoué ({status})");
    }

    println!("::warning::sccache en panne, nouvel essai sans cache");
    check(
        Command::new(program)
            .args(args)
            .current_dir(dir)
            .env("RUSTC_WRAPPER", ""),
    )?;
    // Les étapes suivantes n'ont pas à retomber sur la même panne.
    export("RUSTC_WRAPPER", "")
}

/// Relaie stderr ligne à ligne en y cherchant une panne de sccache.
fn run_watched(command: &mut Command) -> Result<(ExitStatus, bool)> {
    let mut child = command
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("lancement de {:?}", command.get_program()))?;
    let mut cache_failure = false;
    let mut reader = BufReader::new(child.stderr.take().expect("stderr redirigé"));
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line)? > 0 {
        std::io::stderr().write_all(&line)?;
        cache_failure |= is_cache_failure(&String::from_utf8_lossy(&line));
        line.clear();
    }
    Ok((child.wait()?, cache_failure))
}

fn is_cache_failure(line: &str) -> bool {
    FAILURE_MARKERS.iter().any(|marker| line.contains(marker))
}

fn start_server(sccache: &Path, configure: impl Fn(&mut Command)) -> bool {
    // Un serveur resté d'un job précédent n'aurait pas les identifiants de celui-ci.
    let _ = Command::new(sccache)
        .arg("--stop-server")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let mut start = Command::new(sccache);
    configure(&mut start);
    check(start.arg("--start-server")).is_ok()
}

fn without_remote(command: &mut Command) {
    for name in REMOTE_VARS {
        command.env_remove(name);
    }
}

/// Transmet une variable aux étapes suivantes du job.
fn export(name: &str, value: &str) -> Result<()> {
    if let Some(path) = env::var_os("GITHUB_ENV") {
        writeln!(
            OpenOptions::new().append(true).create(true).open(path)?,
            "{name}={value}"
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ne_confond_pas_un_echec_de_compilation_avec_une_panne_du_cache() {
        assert!(is_cache_failure("sccache: error: failed to connect"));
        assert!(is_cache_failure(
            "  process didn't exit successfully: `sccache rustc -vV` (exit status: 2)"
        ));
        assert!(!is_cache_failure("error[E0308]: mismatched types"));
        assert!(!is_cache_failure(
            "  process didn't exit successfully: `sccache /root/.cargo/bin/rustc --crate-name x`"
        ));
        assert!(!is_cache_failure(
            "sccache: warning: The server looks like it shut down unexpectedly, compiling locally instead"
        ));
    }
}
