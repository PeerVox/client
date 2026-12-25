//! Reporte dans `frontend/` les changements client du dépôt principal PeerVox.
//!
//! Fusion à trois, fichier par fichier : base = commit noté dans `frontend/UPSTREAM`,
//! « theirs » = la référence demandée (défaut : `upstream/main`). Les renommages propres au
//! client sont appliqués aux deux versions amont avant la fusion, pour qu'ils ne produisent
//! pas de conflit.
//!
//! ```text
//! git remote add upstream git@github.com:PeerVox/PeerVox.git   # une fois
//! git fetch upstream
//! cargo xtask sync-upstream [--dry-run] [REF]
//! ```
//!
//! Les conflits restent dans les fichiers avec les marqueurs habituels. Rien n'est committé.

use std::{collections::BTreeMap, env, fs, path::Path, process::Command};

use anyhow::{Context, Result};
use regex::{Captures, Regex};

use crate::{output, repo_root};

const PREFIXES: [(&str, &str); 2] = [
    ("packages/web/", "frontend/"),
    ("packages/shared/", "frontend/shared/"),
];
/// Générés ou propres au client : à reporter à la main.
const MANUAL: [&str; 2] = ["frontend/package.json", "frontend/shared/package.json"];

type Blob = Option<Vec<u8>>;

pub fn run(args: &[&str]) -> Result<()> {
    let dry_run = args.contains(&"--dry-run");
    let reference = args
        .iter()
        .find(|arg| **arg != "--dry-run")
        .unwrap_or(&"upstream/main");
    let root = repo_root()?;
    let marker = root.join("frontend/UPSTREAM");
    let base_rev = fs::read_to_string(&marker)?;
    let base_rev = base_rev
        .split_whitespace()
        .next()
        .context("frontend/UPSTREAM vide")?;
    let target = output(git(&root).args(["rev-parse", &format!("{reference}^{{commit}}")]))?;
    let changed = output(
        git(&root)
            .args([
                "-c",
                "core.quotePath=false",
                "diff",
                "--name-only",
                "--no-renames",
            ])
            .args([base_rev, &target, "--"])
            .args(PREFIXES.map(|(source, _)| source)),
    )?;

    let renames = Renames::new();
    let mut report: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for source in changed.lines() {
        let path = client_path(source).context("chemin hors du client")?;
        let full = root.join(&path);
        let ours = fs::read(&full).ok();
        let base = blob(&root, &renames, base_rev, source)?;
        let theirs = blob(&root, &renames, &target, source)?;
        let (status, write) = decide(&path, ours, base, theirs)?;
        report.entry(status).or_default().push(path);
        if dry_run {
            continue;
        }
        match write {
            Write::Nothing => {}
            Write::Delete => fs::remove_file(&full)?,
            Write::Content(content) => {
                fs::create_dir_all(full.parent().context("chemin sans dossier")?)?;
                fs::write(&full, content)?;
            }
        }
    }

    for (status, paths) in &report {
        println!("{status} : {}", paths.len());
        if status.starts_with("conflit") || status.starts_with("à reporter") {
            for path in paths {
                println!("    {path}");
            }
        }
    }
    if !dry_run {
        fs::write(&marker, format!("{target}\n"))?;
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Write {
    Nothing,
    Delete,
    Content(Vec<u8>),
}

fn decide(path: &str, ours: Blob, base: Blob, theirs: Blob) -> Result<(&'static str, Write)> {
    if ours == theirs {
        return Ok(("déjà à jour", Write::Nothing));
    }
    if MANUAL.contains(&path) {
        return Ok(("à reporter à la main", Write::Nothing));
    }
    let unchanged = ours == base;
    Ok(match (ours, theirs) {
        (_, None) if unchanged => ("supprimé", Write::Delete),
        (_, Some(theirs)) if unchanged => ("repris", Write::Content(theirs)),
        (_, None) => (
            "conflit : supprimé en amont, modifié chez nous",
            Write::Nothing,
        ),
        (None, _) => (
            "conflit : modifié en amont, absent chez nous",
            Write::Nothing,
        ),
        (Some(ours), Some(theirs)) => {
            let (content, clean) = merge(ours, base.unwrap_or_default(), theirs)?;
            let status = if clean {
                "fusionné"
            } else {
                "conflit : marqueurs à résoudre"
            };
            (status, Write::Content(content))
        }
    })
}

fn merge(ours: Vec<u8>, base: Vec<u8>, theirs: Vec<u8>) -> Result<(Vec<u8>, bool)> {
    let dir = env::temp_dir().join(format!("xtask-merge-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let mut command = Command::new("git");
    command.args([
        "merge-file",
        "-p",
        "-L",
        "client",
        "-L",
        "base",
        "-L",
        "amont",
    ]);
    for (name, content) in [("client", &ours), ("base", &base), ("amont", &theirs)] {
        let path = dir.join(name);
        fs::write(&path, content)?;
        command.arg(path);
    }
    let out = command.output()?;
    fs::remove_dir_all(&dir)?;
    // Le code de sortie est le nombre de conflits ; au-delà de 127, une erreur.
    Ok(match out.status.code() {
        Some(0) => (out.stdout, true),
        Some(1..=127) => (out.stdout, false),
        _ => (ours, false), // fichier binaire : on garde le nôtre
    })
}

fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(root);
    command
}

fn client_path(source: &str) -> Option<String> {
    PREFIXES.iter().find_map(|(from, to)| {
        let rest = source.strip_prefix(from)?;
        Some(format!(
            "{to}{}",
            rest.replace("BackspaceMark", "PeerVoxMark")
        ))
    })
}

/// Contenu amont, renommages appliqués ; `None` si le fichier n'existe pas à ce commit.
fn blob(root: &Path, renames: &Renames, rev: &str, path: &str) -> Result<Blob> {
    let out = git(root)
        .args(["show", &format!("{rev}:{path}")])
        .output()?;
    if !out.status.success() {
        return Ok(None);
    }
    Ok(Some(match String::from_utf8(out.stdout) {
        Ok(text) => renames.apply(&text).into_bytes(),
        Err(binary) => binary.into_bytes(),
    }))
}

struct Renames {
    window: Regex,
    cast: Regex,
    events: Regex,
}

impl Renames {
    fn new() -> Self {
        Self {
            window: Regex::new(r"\b(window|w)(\??)\.backspace\b").expect("motif valide"),
            cast: Regex::new(
                r"(\(window as )\{ backspace(\??: \w+ \}\)\??)\.backspace\b",
            )
            .expect("motif valide"),
            events: Regex::new(
                r"backspace://(window-maximized|notification-click|keybind-action|session-restored|session-restore-unavailable|session-ready|session-event)",
            )
            .expect("motif valide"),
        }
    }

    fn apply(&self, text: &str) -> String {
        let text = text
            .replace("@backspace/", "@peervox/")
            .replace("BackspaceApiClient", "PeerVoxApiClient")
            .replace("BackspaceElectronAPI", "PeerVoxElectronAPI")
            .replace("BackspaceMark", "PeerVoxMark")
            .replace("MobileBackspaceScreen", "MobilePeerVoxScreen")
            .replace("isBackspaceDeepLink", "isPeerVoxDeepLink");
        let text = self.window.replace_all(&text, |found: &Captures| {
            let whole = found.get(0).expect("groupe 0");
            if is_domain(&text[whole.end()..]) {
                whole.as_str().to_owned()
            } else {
                format!("{}{}.peervox", &found[1], &found[2])
            }
        });
        let text = self.cast.replace_all(&text, "${1}{ peervox${2}.peervox");
        let text = text
            .replace("Window['backspace']", "Window['peervox']")
            .replace("(window, 'backspace'", "(window, 'peervox'");
        self.events.replace_all(&text, "peervox://$1").into_owned()
    }
}

/// `w.backspace.example` est un nom de domaine, pas l'API de la fenêtre.
fn is_domain(rest: &str) -> bool {
    let rest = rest.strip_prefix(['-', '.']).unwrap_or(rest);
    ["test", "example", "com", "thelasky"]
        .iter()
        .any(|word| rest.starts_with(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renomme_l_api_mais_pas_les_domaines() {
        let renames = Renames::new();
        for (from, to) in [
            ("window.backspace.send()", "window.peervox.send()"),
            ("w?.backspace?.send", "w?.peervox?.send"),
            (
                "https://w.backspace.example/",
                "https://w.backspace.example/",
            ),
            (
                "w.backspace-test.thelasky.fr",
                "w.backspace-test.thelasky.fr",
            ),
            ("import '@backspace/shared'", "import '@peervox/shared'"),
            (
                "delete (window as { backspace?: unknown }).backspace;",
                "delete (window as { peervox?: unknown }).peervox;",
            ),
            (
                "defineProperty(window, 'backspace', {",
                "defineProperty(window, 'peervox', {",
            ),
            ("backspace://session-ready", "peervox://session-ready"),
            ("backspace://invite/x", "backspace://invite/x"),
        ] {
            assert_eq!(renames.apply(from), to);
        }
    }

    #[test]
    fn decide_du_sort_de_chaque_fichier() {
        let some = |text: &str| Some(text.as_bytes().to_vec());
        let status = |ours, base, theirs| decide("frontend/a.ts", ours, base, theirs).unwrap();
        assert_eq!(status(some("a"), some("a"), some("a")).0, "déjà à jour");
        assert_eq!(
            status(some("a"), some("a"), None),
            ("supprimé", Write::Delete)
        );
        assert_eq!(
            status(None, None, some("b")),
            ("repris", Write::Content(b"b".to_vec()))
        );
        assert!(status(some("c"), some("a"), None).0.starts_with("conflit"));
        assert!(status(None, some("a"), some("b")).0.starts_with("conflit"));
        let (state, _) = decide(MANUAL[0], some("c"), some("a"), some("b")).unwrap();
        assert_eq!(state, "à reporter à la main");
    }

    #[test]
    fn traduit_les_chemins_amont() {
        assert_eq!(
            client_path("packages/web/src/BackspaceMark.tsx").as_deref(),
            Some("frontend/src/PeerVoxMark.tsx")
        );
        assert_eq!(client_path("packages/server/a.ts"), None);
    }
}
