//! Active le module GStreamer `gst/bsmidfix.c` pour le processus web de
//! WebKitGTK (voix distantes muettes au-delà de la première). Le module est
//! embarqué dans le binaire : aucun fichier à installer, AppImage comprise.

use std::{env, fs, path::Path};

const PLUGIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libgstbsmidfix.so"));

/// À appeler avant toute création de WebView : le processus web hérite de ces
/// variables d'environnement.
pub fn enable(cache_dir: &Path) {
    if PLUGIN.is_empty() {
        eprintln!("Correctif GStreamer absent de ce build : voix multiples non garanties");
        return;
    }
    if let Err(error) = install(cache_dir) {
        eprintln!("Correctif GStreamer non activé : {error}");
    }
}

fn install(cache_dir: &Path) -> std::io::Result<()> {
    let dir = cache_dir.join("gst");
    fs::create_dir_all(&dir)?;
    let target = dir.join("libgstbsmidfix.so");
    if fs::read(&target).ok().as_deref() != Some(PLUGIN) {
        // Renommage atomique : un autre processus peut avoir le fichier chargé.
        let staging = dir.join(format!(".bsmidfix.{}", std::process::id()));
        fs::write(&staging, PLUGIN)?;
        fs::rename(&staging, &target)?;
    }
    let log = cache_dir.join("gst").join("bsmidfix.log");
    let _ = fs::remove_file(&log);
    env::set_var("BSMIDFIX_LOG", log);
    prepend("GST_PLUGIN_PATH", &dir.to_string_lossy(), ':');
    prepend("GST_TRACERS", "bsmidfix", ';');
    Ok(())
}

fn prepend(name: &str, value: &str, separator: char) {
    let joined = match env::var(name) {
        Ok(current) if !current.is_empty() => format!("{value}{separator}{current}"),
        _ => value.to_owned(),
    };
    env::set_var(name, joined);
}
