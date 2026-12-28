//! Efface le service worker laissé dans le profil WebView2 par une ancienne version.
//!
//! Il ressert l'interface d'alors à la place de celle du binaire. Le nettoyage du frontend
//! (`serviceWorkerCleanup.ts`) n'y peut rien : il est dans l'interface qui ne se charge pas.

use std::{fs, io, path::Path};

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Wry,
};

/// Un plugin, car Tauri crée la fenêtre avant d'appeler `setup` : trop tard, WebView2 a déjà
/// ouvert son profil.
pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("stale-ui")
        .setup(|app, _| {
            // Un échec ne doit pas empêcher l'application de démarrer.
            let message = match purge(&app.path().app_local_data_dir()?) {
                Ok(false) => return Ok(()),
                Ok(true) => "ancienne interface en cache effacée".to_owned(),
                Err(error) => format!("ancienne interface en cache non effacée : {error}"),
            };
            crate::diagnostics::record(app, "app", &message);
            Ok(())
        })
        .build()
}

/// Renvoie `true` si un cache a été retiré. Le reste du profil (session, réglages) est gardé.
fn purge(data_dir: &Path) -> io::Result<bool> {
    let profile = data_dir.join("EBWebView").join("Default");
    let trash = profile.join("Service Worker.old");
    // Reste d'une suppression interrompue.
    remove_if_present(&trash)?;
    // Renommer d'abord : si une autre fenêtre de PeerVox utilise le profil, Windows refuse et
    // rien n'est effacé à moitié.
    match fs::rename(profile.join("Service Worker"), &trash) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    }
    remove_if_present(&trash)?;
    Ok(true)
}

fn remove_if_present(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn data_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pv-stale-ui-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("EBWebView/Default/Local Storage")).unwrap();
        dir
    }

    #[test]
    fn efface_le_service_worker_et_garde_le_reste_du_profil() {
        let dir = data_dir("purge");
        let profile = dir.join("EBWebView/Default");
        fs::create_dir_all(profile.join("Service Worker/CacheStorage")).unwrap();
        fs::write(profile.join("Service Worker/CacheStorage/index"), "vieux").unwrap();
        fs::create_dir_all(profile.join("Service Worker.old")).unwrap();
        fs::write(profile.join("Local Storage/session"), "garde").unwrap();

        assert!(purge(&dir).unwrap());

        assert!(!profile.join("Service Worker").exists());
        assert!(!profile.join("Service Worker.old").exists());
        assert!(profile.join("Local Storage/session").exists());
        assert!(!purge(&dir).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn premier_lancement_sans_profil() {
        let dir = data_dir("vide");
        fs::remove_dir_all(&dir).unwrap();
        assert!(!purge(&dir).unwrap());
    }

    #[test]
    fn profil_utilise_rien_n_est_efface() {
        let dir = data_dir("verrou");
        let cache = dir.join("EBWebView/Default/Service Worker");
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join("a"), "a").unwrap();
        let open = fs::File::create(cache.join("LOCK")).unwrap();

        assert!(purge(&dir).is_err());
        assert!(cache.join("a").exists());

        drop(open);
        fs::remove_dir_all(dir).unwrap();
    }
}
