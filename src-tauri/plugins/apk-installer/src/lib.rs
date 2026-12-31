//! Mise à jour d'un APK installé hors Play Store : le module Kotlin télécharge
//! par la pile réseau d'Android (ses certificats racine) puis ouvre l'installeur
//! du système. La vérification de signature reste côté Rust (`updater.rs`).

use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

#[cfg(target_os = "android")]
mod android {
    use std::path::Path;

    use serde::Serialize;
    use tauri::plugin::PluginHandle;
    use tauri::Runtime;

    pub struct ApkInstaller<R: Runtime>(pub(crate) PluginHandle<R>);

    #[derive(Serialize)]
    struct DownloadArgs<'a> {
        url: &'a str,
        path: &'a Path,
    }

    #[derive(Serialize)]
    struct InstallArgs<'a> {
        path: &'a Path,
    }

    impl<R: Runtime> ApkInstaller<R> {
        /// Télécharge `url` dans `path`. Bloquant : à appeler hors du runtime async.
        pub fn download(&self, url: &str, path: &Path) -> Result<(), String> {
            self.0
                .run_mobile_plugin::<serde_json::Value>("download", DownloadArgs { url, path })
                .map(drop)
                .map_err(|e| e.to_string())
        }

        /// Ouvre l'installeur d'Android sur l'APK `path`.
        pub fn install(&self, path: &Path) -> Result<(), String> {
            self.0
                .run_mobile_plugin::<serde_json::Value>("install", InstallArgs { path })
                .map(drop)
                .map_err(|e| e.to_string())
        }
    }
}

#[cfg(target_os = "android")]
pub use android::ApkInstaller;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("apk-installer")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            {
                use tauri::Manager;
                let handle =
                    _api.register_android_plugin("app.peervox.apkinstaller", "ApkInstallerPlugin")?;
                _app.manage(ApkInstaller(handle));
            }
            Ok(())
        })
        .build()
}
