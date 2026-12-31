//! Shell Tauri 2 : commandes IPC étroites appelées par l'adaptateur
//! `frontend/src/platform/tauriBridge.ts` (équivalent du preload Electron).
//! Aucune commande générique (filesystem, exécution) n'est exposée.

mod commands;
mod diagnostics;
#[cfg(target_os = "linux")]
mod gst_fix;
mod model;
#[cfg(target_os = "linux")]
mod ptt_portal;
#[cfg(windows)]
mod stale_ui;
mod state;
mod updater;
mod vault;
mod voice;
mod window;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::{
    webview::{PermissionKind, PermissionResponse, Webview},
    AppHandle, Emitter, Manager, Runtime, WebviewWindow,
};
use tauri_plugin_notification::NotificationExt;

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
    #[cfg(desktop)]
    window.minimize().map_err(|e| e.to_string())?;
    // Android et iOS : fenêtre unique, toujours plein écran.
    #[cfg(mobile)]
    let _ = window;
    Ok(())
}

#[tauri::command]
fn window_toggle_maximize(window: WebviewWindow) -> Result<(), String> {
    #[cfg(desktop)]
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())?;
    } else {
        window.maximize().map_err(|e| e.to_string())?;
    }
    #[cfg(mobile)]
    let _ = window;
    Ok(())
}

#[tauri::command]
fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_focus(window: WebviewWindow) -> Result<(), String> {
    crate::window::reveal(&window)
}

fn is_trusted_permission_url(url: &url::Url) -> bool {
    let app_protocol =
        url.scheme() == "tauri" && url.host_str() == Some("localhost") && url.port().is_none();
    let wry_app_origin = matches!(url.scheme(), "http" | "https")
        && url.host_str() == Some("tauri.localhost")
        && url.port().is_none();
    let dev_server = cfg!(debug_assertions)
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
        && url.port() == Some(1420);

    app_protocol || wry_app_origin || dev_server
}

fn handle_webview_permission<R: Runtime>(
    webview: Webview<R>,
    kind: PermissionKind,
) -> PermissionResponse {
    // Android : la demande arrive sur le thread UI, et `url()` attend une réponse de ce même
    // thread (blocage jusqu'au délai de 10 s de wry, puis arrêt de l'app par Android). La
    // fenêtre principale suffit : Android renvoie de toute façon à sa propre autorisation.
    let trusted_url = cfg!(target_os = "android")
        || webview
            .url()
            .is_ok_and(|url| is_trusted_permission_url(&url));
    if webview.label() != "main" || !trusted_url {
        return PermissionResponse::Deny;
    }

    match kind {
        PermissionKind::Microphone | PermissionKind::Camera | PermissionKind::DisplayCapture => {
            // WebKitGTK defaults to denial when the app does not explicitly approve media.
            // Only the embedded first-party UI reaches this branch.
            #[cfg(target_os = "linux")]
            {
                PermissionResponse::Allow
            }
            // Preserve the OS/WebView consent flow on platforms that provide one.
            #[cfg(not(target_os = "linux"))]
            {
                PermissionResponse::Default
            }
        }
        // WebView2 may report display capture as `Other`; leave its native decision intact.
        PermissionKind::Other => {
            #[cfg(target_os = "linux")]
            {
                PermissionResponse::Deny
            }
            #[cfg(not(target_os = "linux"))]
            {
                PermissionResponse::Default
            }
        }
        _ => PermissionResponse::Deny,
    }
}

#[tauri::command]
fn window_fullscreen(window: WebviewWindow) -> Result<bool, String> {
    let fullscreen = !window.is_fullscreen().map_err(|e| e.to_string())?;
    #[cfg(desktop)]
    window
        .set_fullscreen(fullscreen)
        .map_err(|e| e.to_string())?;
    // Android et iOS : état inchangé, l'application occupe déjà tout l'écran.
    #[cfg(mobile)]
    let fullscreen = !fullscreen;
    Ok(fullscreen)
}

#[tauri::command]
fn is_fullscreen(window: WebviewWindow) -> Result<bool, String> {
    window.is_fullscreen().map_err(|e| e.to_string())
}

/// Ctrl+Shift+I (Cmd+Option+I sous macOS) : ouvre/ferme l'inspecteur web (devtools Tauri 2).
/// L'API n'existe qu'en debug ou avec la feature Cargo `devtools` (builds RC et
/// builds de diagnostic) ; hors de ce build la commande rejette au lieu
/// d'exposer l'inspecteur, donc la fonctionnalité reste réservée aux RC.
#[tauri::command]
fn toggle_devtools(window: WebviewWindow) -> Result<(), String> {
    #[cfg(any(debug_assertions, feature = "devtools"))]
    {
        if window.is_devtools_open() {
            window.close_devtools();
        } else {
            window.open_devtools();
        }
        Ok(())
    }
    #[cfg(not(any(debug_assertions, feature = "devtools")))]
    {
        let _ = window;
        Err("devtools non compilé dans ce build".into())
    }
}

#[tauri::command]
fn window_set_size(window: WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    crate::window::set_size(&window, width, height)
}

#[tauri::command]
fn window_set_position(window: WebviewWindow, x: i32, y: i32) -> Result<(), String> {
    crate::window::set_position(&window, x, y)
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
    // Avant la première WebView : le processus web hérite de l'environnement.
    #[cfg(target_os = "linux")]
    if let Some(cache) = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".cache")))
    {
        gst_fix::enable(&cache.join("chat.backspace.client"));
    }
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .on_permission_request(handle_webview_permission);
    #[cfg(windows)]
    let builder = builder.plugin(stale_ui::plugin());
    // Mise à jour de l'APK installé hors Play Store (voir updater.rs).
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_apk_installer::init());
    #[cfg(desktop)]
    let builder = builder.plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, _shortcut, event| {
                let _ = app.emit(
                    "peervox://keybind-action",
                    serde_json::json!({
                        "actionId": "pushToTalk",
                        "pressed": event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed
                    }),
                );
            })
            .build(),
    );
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        None,
    ));
    // Mise à jour automatique (manifeste signé) + relance après installation.
    // La clé publique vient de PEERVOX_UPDATE_PUBKEY (build.rs) ; les endpoints
    // par canal sont fournis par `updater::update_check`.
    #[cfg(desktop)]
    let builder = {
        let mut updater = tauri_plugin_updater::Builder::new();
        if let Some(key) = option_env!("PEERVOX_UPDATE_PUBKEY").filter(|key| !key.is_empty()) {
            updater = updater.pubkey(key);
        }
        builder
            .plugin(updater.build())
            .plugin(tauri_plugin_process::init())
    };
    #[cfg(target_os = "macos")]
    let builder = builder.on_window_event(|window, event| {
        if window.label() != "main" {
            return;
        }
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            crate::window::close_requested(window, api);
        }
    });
    builder
        .setup(|app| {
            app.manage(crate::commands::PttShortcutState::default());
            let click_app = app.handle().clone();
            app.notification()
                .on_action(move |action| {
                    if action.action_id() != "tap" {
                        return;
                    }
                    let Some(notification) = action.notification() else {
                        return;
                    };
                    if let Some(window) = click_app.get_webview_window("main") {
                        let _ = crate::window::reveal(&window);
                    }
                    let mut payload = serde_json::Map::new();
                    for key in ["channelId", "spaceId", "userId"] {
                        if let Some(serde_json::Value::String(value)) =
                            notification.extra().get(key)
                        {
                            payload
                                .insert(key.to_owned(), serde_json::Value::String(value.clone()));
                        }
                    }
                    // Une demande d'ami n'a pas de canal : l'auteur suffit au frontend.
                    if payload.contains_key("channelId") || payload.contains_key("userId") {
                        let _ = click_app.emit(
                            "peervox://notification-click",
                            serde_json::Value::Object(payload),
                        );
                    }
                })
                .map_err(std::io::Error::other)?;

            let config_dir = app.path().app_config_dir()?;
            fs::create_dir_all(&config_dir)?;
            let state = Arc::new(crate::state::BackendState::new(
                config_dir.join("last-session-origin"),
            ));
            app.manage(state.clone());
            app.manage(crate::voice::VoiceEngine::default());

            #[cfg(desktop)]
            if let Some(window) = app.get_webview_window("main") {
                crate::window::configure_native_decorations(&window)
                    .map_err(std::io::Error::other)?;
                let window_state_path = config_dir.join("window-state.json");
                if let Err(error) = crate::window::restore(&window, &window_state_path) {
                    eprintln!("Restauration de la fenêtre ignorée : {error}");
                }
                crate::window::watch_geometry(window.clone(), window_state_path);
                crate::window::watch_maximize_state(app.handle().clone(), window.clone());
            }

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::commands::restore_at_startup(handle, state).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_version,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_close,
            window_focus,
            window_fullscreen,
            is_fullscreen,
            toggle_devtools,
            window_set_size,
            window_set_position,
            instance_url_get,
            instance_url_set,
            instance_url_clear,
            crate::commands::auth_login,
            crate::commands::auth_register,
            crate::commands::auth_logout,
            crate::commands::auth_restore,
            crate::commands::token_store,
            crate::commands::token_load,
            crate::commands::token_delete,
            crate::commands::vault_available,
            crate::commands::vault_load,
            crate::commands::vault_store,
            crate::commands::vault_delete,
            crate::commands::session_status,
            crate::commands::session_snapshot,
            crate::commands::spaces_list,
            crate::commands::spaces_create,
            crate::commands::channels_list,
            crate::commands::channel_list,
            crate::commands::channels_create,
            crate::commands::messages_list,
            crate::commands::messages_send,
            crate::commands::message_send,
            crate::commands::messages_edit,
            crate::commands::messages_delete,
            crate::commands::dm_list,
            crate::commands::dm_create,
            crate::commands::dm_send,
            crate::commands::presence_update,
            crate::commands::send_notification,
            crate::commands::ptt_set_shortcut,
            crate::commands::set_badge_count,
            crate::commands::autostart_set_enabled,
            crate::commands::autostart_is_enabled,
            crate::diagnostics::diagnostics_log,
            crate::voice::voice_engine,
            crate::updater::update_check,
            crate::updater::update_get_channel,
            crate::updater::update_set_channel,
            crate::updater::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("échec de construction du shell Tauri")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = crate::window::reveal(&window);
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

#[cfg(test)]
mod tests {
    use super::normalize_instance_url;

    #[test]
    fn accepte_une_origine_http_s() {
        assert_eq!(
            normalize_instance_url(" https://a.example/ ").unwrap(),
            "https://a.example"
        );
        assert_eq!(
            normalize_instance_url("http://localhost:3005").unwrap(),
            "http://localhost:3005"
        );
    }

    #[test]
    fn refuse_schema_chemin_ou_identifiants() {
        for bad in [
            "ftp://a",
            "a.example",
            "https://",
            "https://a/x",
            "https://u@a",
            "https://a?x=1",
        ] {
            assert!(normalize_instance_url(bad).is_err(), "{bad}");
        }
    }
}
