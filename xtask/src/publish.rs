//! Publication d'un tag : release GitHub, puis manifeste de mise à jour intégrée.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{ensure, Context, Result};
use semver::Version;
use serde_json::{json, Map, Value};

use crate::{check, output};

/// Le manifeste n'est publié que si toutes ces plateformes sont signées.
/// Le plugin cherche `{os}-{arch}-{paquet}` : chaque format installé doit avoir son entrée,
/// sinon une installation `.deb`/`.rpm` (celle d'`install.sh`) ne se met jamais à jour.
/// `android-aarch64` sert à la mise à jour de l'APK (updater.rs, côté Android).
const PLATFORMS: [&str; 6] = [
    "linux-x86_64-appimage",
    "linux-x86_64-deb",
    "linux-x86_64-rpm",
    "linux-x86_64-appimage-arch",
    "windows-x86_64-nsis",
    "android-aarch64",
];
const BRANCH: &str = "update-manifests";

/// Écrit `signatures/<plateforme>.sig` et `.name`. Sans clé, le build reste non signé.
pub fn sign(artifact: &Path, platform: &str) -> Result<()> {
    ensure!(
        PLATFORMS.contains(&platform),
        "plateforme inconnue : {platform}"
    );
    let set = |name| env::var(name).is_ok_and(|value: String| !value.is_empty());
    if !set("TAURI_SIGNING_PRIVATE_KEY") || !set("TAURI_SIGNING_PUBLIC_KEY") {
        println!("::warning::Secrets TAURI_SIGNING_* absents : {platform} non signé");
        return Ok(());
    }
    let build_id = env::var("BUILD_ID").context("BUILD_ID absent")?;
    let cli = env::var("TAURI_CLI_VERSION").context("TAURI_CLI_VERSION absent")?;
    let version = build_id.strip_prefix('v').unwrap_or(&build_id);
    check(
        Command::new("npx")
            .args(["--yes", &format!("@tauri-apps/cli@{cli}")])
            .args(["signer", "sign", "--app-version", version])
            .arg(artifact),
    )?;
    let name = artifact
        .file_name()
        .and_then(|name| name.to_str())
        .context("nom d'artefact invalide")?;
    let dir = Path::new("signatures");
    fs::create_dir_all(dir)?;
    fs::rename(
        artifact.with_file_name(format!("{name}.sig")),
        dir.join(format!("{platform}.sig")),
    )?;
    fs::write(dir.join(format!("{platform}.name")), name)?;
    Ok(())
}

pub fn publish(tag: &str, assets: &Path, signatures: &Path) -> Result<()> {
    let (version, manifest) = channel(tag)?;

    let mut files: Vec<PathBuf> = fs::read_dir(assets)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    ensure!(!files.is_empty(), "aucun fichier dans {}", assets.display());

    // Jamais de remplacement : une release existante fait échouer le job.
    let mut create = Command::new("gh");
    create.args(["release", "create", tag]).args(&files);
    create.args(["--verify-tag", "--title", tag, "--generate-notes"]);
    if !version.pre.is_empty() {
        create.arg("--prerelease");
    }
    check(&mut create)?;

    let missing = PLATFORMS.iter().find(|platform| {
        fs::metadata(signatures.join(format!("{platform}.sig")))
            .map_or(true, |file| file.len() == 0)
    });
    if let Some(platform) = missing {
        println!("::warning::Signature {platform} absente : {manifest} non publié");
        return Ok(());
    }

    let var = |name| env::var(name).with_context(|| format!("{name} absent"));
    let base = format!(
        "{}/{}/releases/download/{tag}",
        var("GITHUB_SERVER_URL")?,
        var("GITHUB_REPOSITORY")?
    );
    let date = output(Command::new("date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?;
    let content = manifest_json(&version, &date, &base, signatures)?;
    push_manifest(&version, manifest, &content)
}

/// Une rc alimente le canal d'aperçu, une version stable le canal stable.
fn channel(tag: &str) -> Result<(Version, &'static str)> {
    let version = tag
        .strip_prefix('v')
        .and_then(|text| Version::parse(text).ok());
    let manifest = version.as_ref().and_then(|version| {
        let rc = version
            .pre
            .strip_prefix("rc.")
            .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
        match (version.build.is_empty(), version.pre.is_empty(), rc) {
            (true, true, _) => Some("latest.json"),
            (true, false, true) => Some("latest-preview.json"),
            _ => None,
        }
    });
    version
        .zip(manifest)
        .with_context(|| format!("Tag de release non pris en charge : {tag}"))
}

fn manifest_json(version: &Version, date: &str, base: &str, signatures: &Path) -> Result<String> {
    let mut platforms = Map::new();
    for platform in PLATFORMS {
        let read = |extension| {
            let path = signatures.join(format!("{platform}.{extension}"));
            fs::read_to_string(&path).with_context(|| path.display().to_string())
        };
        let url = format!("{base}/{}", read("name")?.trim());
        platforms.insert(
            platform.into(),
            json!({ "url": url, "signature": read("sig")? }),
        );
    }
    Ok(serde_json::to_string_pretty(&json!({
        "version": version.to_string(),
        "notes": format!("PeerVox {version}"),
        "pub_date": date,
        "platforms": platforms,
    }))?)
}

fn push_manifest(version: &Version, manifest: &str, content: &str) -> Result<()> {
    let tree = env::temp_dir().join(format!("xtask-manifests-{}", std::process::id()));
    let git = |args: &[&str]| check(Command::new("git").arg("-C").arg(&tree).args(args));
    let add_tree = |args: &[&str]| {
        check(
            Command::new("git")
                .args(["worktree", "add", "--quiet", "--detach"])
                .arg(&tree)
                .args(args),
        )
    };

    // 0 : la branche existe ; 2 : elle n'existe pas ; autre : le dépôt distant ne répond pas.
    let remote = Command::new("git")
        .args(["ls-remote", "--exit-code", "--heads", "origin", BRANCH])
        .stdout(Stdio::null())
        .status()?;
    match remote.code() {
        Some(0) => {
            check(Command::new("git").args(["fetch", "--quiet", "origin", BRANCH]))?;
            add_tree(&["FETCH_HEAD"])?;
        }
        Some(2) => {
            add_tree(&[])?;
            git(&["checkout", "--quiet", "--orphan", BRANCH])?;
            git(&["rm", "-rfq", "."])?;
        }
        _ => anyhow::bail!("lecture de la branche {BRANCH} impossible ({remote})"),
    }

    let path = tree.join(manifest);
    let current = match fs::read_to_string(&path) {
        Ok(text) => Some(manifest_version(&text)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    if let Some(current) = current.filter(|current| current > version) {
        println!("{manifest} déjà en {current} : {version} ne le rétrograde pas.");
    } else {
        fs::write(&path, content)?;
        git(&["add", manifest])?;
        git(&[
            "-c",
            "user.name=github-actions[bot]",
            "-c",
            "user.email=41898282+github-actions[bot]@users.noreply.github.com",
            "commit",
            "--quiet",
            "-m",
            &format!("ci: publier {manifest} {version}"),
        ])?;
        git(&[
            "push",
            "--quiet",
            "origin",
            &format!("HEAD:refs/heads/{BRANCH}"),
        ])?;
        println!("{manifest} publié ({version}).");
    }
    check(
        Command::new("git")
            .args(["worktree", "remove", "--force"])
            .arg(&tree),
    )
}

fn manifest_version(text: &str) -> Result<Version> {
    let value: Value = serde_json::from_str(text)?;
    let version = value["version"]
        .as_str()
        .context("manifeste sans version")?;
    Ok(Version::parse(version)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choisit_le_canal_selon_le_tag() {
        assert_eq!(channel("v1.0.0-rc.46").unwrap().1, "latest-preview.json");
        assert_eq!(channel("v1.0.0").unwrap().1, "latest.json");
        for tag in [
            "1.0.0",
            "v1.0",
            "v1.0.0-beta.1",
            "v1.0.0-rc.x",
            "v1.0.0+build",
        ] {
            assert!(channel(tag).is_err(), "{tag}");
        }
    }

    #[test]
    fn ordonne_les_rc_par_numero_et_avant_la_stable() {
        let version = |tag| channel(tag).unwrap().0;
        assert!(version("v1.0.0-rc.9") < version("v1.0.0-rc.10"));
        assert!(version("v1.0.0-rc.10") < version("v1.0.0"));
    }
}
