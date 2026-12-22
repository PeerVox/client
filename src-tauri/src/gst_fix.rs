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
    let plugin_path = plugin_path_variable(env::var_os("GST_PLUGIN_PATH_1_0").is_some());
    prepend(plugin_path, &dir.to_string_lossy(), ':');
    prepend("GST_TRACERS", "bsmidfix", ';');
    Ok(())
}

/// GStreamer ignore `GST_PLUGIN_PATH` dès que la variante `_1_0` est définie,
/// ce que fait le lanceur de l'AppImage.
fn plugin_path_variable(versioned_is_set: bool) -> &'static str {
    if versioned_is_set {
        "GST_PLUGIN_PATH_1_0"
    } else {
        "GST_PLUGIN_PATH"
    }
}

fn prepend(name: &str, value: &str, separator: char) {
    let joined = match env::var(name) {
        Ok(current) if !current.is_empty() => format!("{value}{separator}{current}"),
        _ => value.to_owned(),
    };
    env::set_var(name, joined);
}

#[cfg(test)]
mod tests {
    use super::plugin_path_variable;

    #[test]
    fn suit_la_variable_que_gstreamer_lit() {
        assert_eq!(plugin_path_variable(true), "GST_PLUGIN_PATH_1_0");
        assert_eq!(plugin_path_variable(false), "GST_PLUGIN_PATH");
    }
}
