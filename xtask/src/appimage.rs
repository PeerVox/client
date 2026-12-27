//! Complète puis contrôle l'AppImage construite sur Arch.
//!
//! Le bundler Tauri oublie le plugin rsaudiofx et écrit un chemin de scanner GStreamer propre
//! à Debian. On corrige l'arborescence, on refait l'image, puis on vérifie l'image **finale** :
//! même WebKitGTK que le paquet Arch, plugins WebRTC chargés depuis le bundle seul.

use std::{
    env, fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{ensure, Context, Result};
use regex::{bytes, Regex};

use crate::{check, output};

const PLUGINS: &str = "usr/lib/gstreamer-1.0";
const SCANNER: &str = "usr/lib/gstreamer-1.0/gst-plugin-scanner";
const HOST_PLUGINS: &str = "/usr/lib/gstreamer-1.0";
const RSAUDIOFX: &str = "libgstrsaudiofx.so";
/// Numérotation du plugin : celle de GStreamer, ou la sienne propre.
const REQUIRED: [(&str, bool); 18] = [
    ("pipewire", false),
    ("webrtc", true),
    ("dtls", true),
    ("srtp", true),
    ("rtpmanager", true),
    ("opus", true),
    ("vpx", true),
    ("pulseaudio", true),
    ("audioconvert", true),
    ("audioresample", true),
    ("app", true),
    ("playback", true),
    ("videoconvert", true),
    ("videoscale", true),
    ("videoconvertscale", true),
    ("videorate", true),
    ("jpeg", true),
    ("rsaudiofx", false),
];
/// Fournies par la glibc de l'hôte, jamais embarquées.
const GLIBC: [&str; 7] = [
    "libc.so.",
    "libm.so.",
    "libpthread.so.",
    "libdl.so.",
    "librt.so.",
    "libresolv.so.",
    "ld-linux",
];

pub fn finish_arch(appimage: &Path) -> Result<()> {
    let appimage = appimage
        .canonicalize()
        .with_context(|| format!("{} introuvable", appimage.display()))?;
    let dist = appimage.parent().context("AppImage sans dossier")?;
    let work = env::temp_dir().join(format!("xtask-appimage-{}", std::process::id()));
    fs::create_dir_all(&work)?;

    let root = extract(&appimage, &work.join("origine"))?;
    add_rsaudiofx(&root)?;
    fix_hook(&root)?;
    repack(&appimage, &root, &work)?;

    let root = extract(&appimage, &work.join("finale"))?;
    let webkit = check_webkit(&root)?;
    let turn = check_turn(&work)?;
    println!("{webkit}\n{turn}");
    fs::write(
        dist.join("webkit-turn-test.txt"),
        format!("{webkit}\n{turn}\n"),
    )?;
    let gstreamer = check_gstreamer(&root, &work)?;
    check_voice_engine(&root)?;

    let architecture = output(Command::new("file").arg("-b").arg(&appimage))?;
    ensure!(
        architecture.contains("x86-64"),
        "architecture inattendue : {architecture}"
    );
    fs::write(
        dist.join("architecture-linux-arch.txt"),
        format!("{architecture}\n"),
    )?;
    fs::write(
        dist.join("STATUS-linux-arch.txt"),
        "Construit nativement sur Arch Linux (WebKitGTK 4.1 + GStreamer Arch) ; AppImage \
         auto-contenue ; plugins WebRTC/média requis vérifiés dans le runtime embarqué.\n",
    )?;
    if let Some(summary) = env::var_os("GITHUB_STEP_SUMMARY") {
        writeln!(
            fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(summary)?,
            "AppImage Arch vérifiée : GStreamer {gstreamer}, {} plugins chargés depuis le bundle",
            REQUIRED.len()
        )?;
    }
    fs::remove_dir_all(&work)?;
    Ok(())
}

/// Contrôle seul le moteur vocal d'une AppImage.
pub fn check_voice(appimage: &Path) -> Result<()> {
    let appimage = appimage
        .canonicalize()
        .with_context(|| format!("{} introuvable", appimage.display()))?;
    let work = env::temp_dir().join(format!("xtask-voice-{}", std::process::id()));
    let checked = extract(&appimage, &work).and_then(|root| check_voice_engine(&root));
    fs::remove_dir_all(&work)?;
    checked
}

/// Le moteur démarre avec les bibliothèques du bundle, donne son adresse, puis s'arrête avec
/// son entrée standard.
fn check_voice_engine(root: &Path) -> Result<()> {
    let address = output(
        Command::new("timeout")
            .arg("20")
            .arg(root.join("usr/bin/peervox-voice"))
            .stdin(Stdio::null())
            .env("GST_PLUGIN_SYSTEM_PATH_1_0", root.join(PLUGINS))
            .env("LD_LIBRARY_PATH", root.join("usr/lib")),
    )
    .context("moteur vocal")?;
    let address: serde_json::Value = serde_json::from_str(address.trim())
        .with_context(|| format!("adresse du moteur vocal illisible : {address}"))?;
    ensure!(address["port"].is_u64(), "moteur vocal sans adresse");
    println!("Moteur vocal OK");
    Ok(())
}

/// L'image s'extrait elle-même, sans FUSE. La variable du job la ferait démarrer à la place.
fn run_image(appimage: &Path) -> Command {
    let mut command = Command::new(appimage);
    command.env_remove("APPIMAGE_EXTRACT_AND_RUN");
    command
}

fn extract(appimage: &Path, into: &Path) -> Result<PathBuf> {
    fs::create_dir_all(into)?;
    output(
        run_image(appimage)
            .arg("--appimage-extract")
            .current_dir(into),
    )?;
    let root = into.join("squashfs-root");
    ensure!(root.is_dir(), "extraction de l'AppImage échouée");
    Ok(root)
}

fn add_rsaudiofx(root: &Path) -> Result<()> {
    ensure!(
        root.join(PLUGINS).join("libgstwebrtc.so").is_file(),
        "libgstwebrtc.so absent du bundle : ni micro ni appel possibles"
    );
    let source = Path::new(HOST_PLUGINS).join(RSAUDIOFX);
    let target = root.join(PLUGINS).join(RSAUDIOFX);
    fs::copy(&source, &target).with_context(|| format!("copie de {}", source.display()))?;

    let present = file_names(&root.join("usr"))?;
    for (name, path) in libraries(&output(Command::new("ldd").arg(&source))?) {
        if GLIBC.iter().any(|glibc| name.starts_with(glibc)) || present.contains(&name) {
            continue;
        }
        println!("Dépendance ajoutée : {name} ({path})");
        fs::copy(&path, root.join("usr/lib").join(&name))?;
    }
    let resolved = output(
        Command::new("ldd")
            .arg(&target)
            .env("LD_LIBRARY_PATH", root.join("usr/lib")),
    )?;
    ensure!(
        !resolved.contains("not found"),
        "dépendances de rsaudiofx absentes :\n{resolved}"
    );
    Ok(())
}

/// Lignes `nom => /chemin (adresse)` de `ldd`.
fn libraries(ldd: &str) -> Vec<(String, String)> {
    ldd.lines()
        .filter_map(|line| {
            let (name, rest) = line.trim().split_once(" => ")?;
            let path = rest.split_whitespace().next()?;
            path.starts_with('/')
                .then(|| (name.to_owned(), path.to_owned()))
        })
        .collect()
}

fn file_names(dir: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.extend(file_names(&entry.path())?);
        } else {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(names)
}

fn fix_hook(root: &Path) -> Result<()> {
    ensure!(
        root.join(SCANNER).is_file(),
        "gst-plugin-scanner absent du bundle"
    );
    let path = root.join("apprun-hooks/linuxdeploy-plugin-gstreamer.sh");
    let hook = fs::read_to_string(&path)
        .with_context(|| format!("lecture de {}", path.display()))?
        .replace(
            "usr/lib/gstreamer1.0/gstreamer-1.0/",
            "usr/lib/gstreamer-1.0/",
        );
    ensure!(hook.contains(SCANNER), "scanner absent du hook GStreamer");
    fs::write(&path, hook)?;
    Ok(())
}

/// Une AppImage est un exécutable suivi d'un squashfs : on garde le premier, on refait le second.
fn repack(appimage: &Path, root: &Path, work: &Path) -> Result<()> {
    let offset: usize = output(run_image(appimage).arg("--appimage-offset"))?
        .trim()
        .parse()
        .context("position du squashfs illisible")?;
    let info = output(
        Command::new("unsquashfs")
            .args(["-s", "-o", &offset.to_string()])
            .arg(appimage),
    )?;
    let compression = compression(&info).context("compression du squashfs inconnue")?;
    let squashfs = work.join("racine.squashfs");
    output(
        Command::new("mksquashfs")
            .arg(root)
            .arg(&squashfs)
            .args(["-comp", compression, "-root-owned", "-noappend"])
            .args(["-no-progress", "-quiet"]),
    )?;
    let mut image = fs::read(appimage)?;
    ensure!(offset < image.len(), "position du squashfs hors du fichier");
    image.truncate(offset);
    image.extend(fs::read(&squashfs)?);
    // Écrit à côté puis renommé : jamais d'image à moitié écrite.
    let next = appimage.with_extension("AppImage.tmp");
    fs::write(&next, image)?;
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755))?;
    fs::rename(&next, appimage)?;
    Ok(())
}

fn compression(unsquashfs: &str) -> Option<&str> {
    unsquashfs
        .lines()
        .find_map(|line| line.trim().strip_prefix("Compression "))
        .map(str::trim)
}

/// Le `.so` embarqué doit être celui du paquet Arch, à l'octet de build-id près.
fn check_webkit(root: &Path) -> Result<String> {
    const LIBRARY: &str = "libwebkit2gtk-4.1.so.0";
    let host = Path::new("/usr/lib").join(LIBRARY).canonicalize()?;
    let bundled = root.join("usr/lib").join(LIBRARY);
    let package = output(Command::new("pacman").args(["-Q", "webkit2gtk-4.1"]))?;
    let id = build_id(&bundled)?;
    ensure!(
        id == build_id(&host)?,
        "WebKitGTK embarqué différent du paquet Arch"
    );
    let library = fs::read(&bundled)?;
    let version = bytes::Regex::new(r"webkitgtk-(2\.\d+\.\d+)")?
        .captures(&library)
        .map(|found| String::from_utf8_lossy(&found[1]).into_owned())
        .context("version source de WebKitGTK introuvable")?;
    Ok(format!(
        "package={}\nembedded_source={version}\nbuild_id={id}",
        package.rsplit(' ').next().unwrap_or(&package)
    ))
}

fn build_id(library: &Path) -> Result<String> {
    output(Command::new("readelf").arg("-n").arg(library))?
        .lines()
        .find_map(|line| line.trim().strip_prefix("Build ID: "))
        .map(str::to_owned)
        .with_context(|| format!("build-id absent de {}", library.display()))
}

/// Le bug WebKit 320931 est noté, pas bloquant : le client le contourne. Tout autre échec l'est.
fn check_turn(work: &Path) -> Result<String> {
    let source = work.join("turn.rs");
    let harness = work.join("turn");
    fs::write(&source, include_str!("../webkit/turn.rs"))?;
    check(
        Command::new("rustc")
            .args(["--edition", "2021", "-o"])
            .arg(&harness)
            .arg(&source),
    )?;
    let raw = output(
        Command::new("xvfb-run")
            .args(["-a", "-s", "-screen 0 1280x800x24"])
            .arg(&harness)
            .env("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "1")
            .env("GDK_BACKEND", "x11"),
    )?;
    turn_verdict(&raw)
}

fn turn_verdict(raw: &str) -> Result<String> {
    let result: serde_json::Value =
        serde_json::from_str(raw).with_context(|| format!("verdict TURN illisible : {raw}"))?;
    let known_bug = result["name"] == "SyntaxError"
        && result["message"]
            .as_str()
            .is_some_and(|message| message.contains("Invalid TURN URL query string"));
    match result["status"].as_str() {
        Some("accepted") => Ok("TURN query test: accepted".to_owned()),
        Some("rejected") if known_bug => Ok(format!(
            "TURN query test: BUG 320931 reproduit ({})",
            result["message"].as_str().unwrap_or_default()
        )),
        _ => anyhow::bail!("test TURN non concluant : {raw}"),
    }
}

/// Charge chaque plugin avec les seules bibliothèques du bundle ; renvoie la version embarquée.
fn check_gstreamer(root: &Path, work: &Path) -> Result<String> {
    let inspect = |args: &[&str]| {
        output(
            Command::new("gst-inspect-1.0")
                .args(args)
                .env("GST_PLUGIN_SYSTEM_PATH_1_0", root.join(PLUGINS))
                .env("GST_PLUGIN_PATH_1_0", "")
                .env("GST_PLUGIN_SCANNER_1_0", root.join(SCANNER))
                .env("GST_REGISTRY", work.join("registre.bin"))
                .env("LD_LIBRARY_PATH", root.join("usr/lib")),
        )
    };
    let banner = inspect(&["--version"])?;
    let bundled = banner
        .lines()
        .find_map(|line| line.strip_prefix("GStreamer "))
        .context("version de GStreamer embarquée illisible")?;
    let host = output(Command::new("pkg-config").args(["--modversion", "gstreamer-1.0"]))?;
    ensure!(
        minor(bundled) == minor(&host),
        "GStreamer embarqué {bundled}, hôte {host}"
    );

    let version = Regex::new(r"(?m)^\s*Version\s+(\S+)")?;
    for (plugin, follows_gstreamer) in REQUIRED {
        let details = inspect(&[plugin]).with_context(|| format!("plugin {plugin}"))?;
        let found = version
            .captures(&details)
            .map_or("absente", |found| found.get(1).map_or("", |v| v.as_str()));
        ensure!(
            !follows_gstreamer || minor(found) == minor(bundled),
            "{plugin} construit pour GStreamer {found}, runtime {bundled}"
        );
        println!("Plugin OK : {plugin} ({found})");
    }
    inspect(&["audiornnoise"]).context("élément audiornnoise")?;
    Ok(bundled.to_owned())
}

fn minor(version: &str) -> Option<&str> {
    version.rsplit_once('.').map(|(minor, _)| minor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_sorties_des_outils() {
        let ldd = "\tlinux-vdso.so.1 (0x1)\n\tliba.so.1 => /usr/lib/liba.so.1 (0x2)\n\tlibb.so => not found\n\t/lib64/ld-linux-x86-64.so.2 (0x3)\n";
        assert_eq!(
            libraries(ldd),
            [("liba.so.1".to_owned(), "/usr/lib/liba.so.1".to_owned())]
        );
        assert_eq!(
            compression("Found a valid SQUASHFS\nCompression zstd\n"),
            Some("zstd")
        );
        assert_eq!(minor("1.28.2"), Some("1.28"));
        assert_eq!(minor("absente"), None);
    }

    #[test]
    fn seul_le_bug_connu_est_tolere() {
        assert!(turn_verdict(r#"{"status":"accepted"}"#).is_ok());
        assert!(turn_verdict(r#"{"status":"rejected","name":"SyntaxError","message":"Invalid TURN URL query string"}"#).is_ok());
        assert!(turn_verdict(r#"{"status":"rejected","name":"TypeError","message":"x"}"#).is_err());
        assert!(turn_verdict(r#"{"status":"timeout"}"#).is_err());
        assert!(turn_verdict("").is_err());
    }
}
