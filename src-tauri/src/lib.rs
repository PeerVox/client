//! Shell Tauri 2 : commandes IPC étroites appelées par l'adaptateur
//! `frontend/src/platform/tauriBridge.ts` (équivalent du preload Electron).
//! Aucune commande générique (filesystem, exécution) n'est exposée.

use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager, WebviewWindow};

const INSTANCE_FILE: &str = "instance_url";

fn instance_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join(INSTANCE_FILE))
}

/// Accepte uniquement une origine http(s) simple (pas de chemin ni d'identifiants).
fn normalize_instance_url(raw: &str) -> Result<String, String> {
    let url = raw.trim().trim_end_matches('/');
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or("l'URL doit commencer par http:// ou https://")?;
    if rest.is_empty() || rest.contains(['/', '@', '?', '#', ' ']) {
        return Err("URL d'instance invalide (origine attendue, sans chemin)".into());
    }
    Ok(url.to_owned())
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> Result<(), String> {
    let maximized = window.is_maximized().map_err(|e| e.to_string())?;
    if maximized {
        window.unmaximize()
    } else {
        window.maximize()
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn instance_url_get(app: AppHandle) -> Result<Option<String>, String> {
    match fs::read_to_string(instance_file(&app)?) {
        Ok(s) => Ok(Some(s.trim().to_owned()).filter(|s| !s.is_empty())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn instance_url_set(app: AppHandle, url: String) -> Result<(), String> {
    let url = normalize_instance_url(&url)?;
    let path = instance_file(&app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(path, url).map_err(|e| e.to_string())
}

#[tauri::command]
fn instance_url_clear(app: AppHandle) -> Result<(), String> {
    match fs::remove_file(instance_file(&app)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_version,
            window_minimize,
            window_toggle_maximize,
            window_close,
            instance_url_get,
            instance_url_set,
            instance_url_clear,
        ])
        .run(tauri::generate_context!())
        .expect("échec du lancement du shell Tauri");
}

#[cfg(test)]
mod tests {
    use super::normalize_instance_url;

    #[test]
    fn accepte_une_origine_http_s() {
        assert_eq!(normalize_instance_url(" https://a.example/ ").unwrap(), "https://a.example");
        assert_eq!(normalize_instance_url("http://localhost:3005").unwrap(), "http://localhost:3005");
    }

    #[test]
    fn refuse_schema_chemin_ou_identifiants() {
        for bad in ["ftp://a", "a.example", "https://", "https://a/x", "https://u@a", "https://a?x=1"] {
            assert!(normalize_instance_url(bad).is_err(), "{bad}");
        }
    }
}
