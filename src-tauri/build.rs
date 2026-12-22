const DEFAULT_UPDATE_BASE_URL: &str =
    "https://git.thelasky.fr/thelasky/backspace-clientrs/raw/branch/update-manifests/";

fn main() {
    // Mise à jour automatique : la clé publique minisign et la variante de build
    // sont injectées à la compilation (jamais committées).
    println!("cargo:rerun-if-env-changed=TAURI_SIGNING_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=BACKSPACE_BUILD_VARIANT");
    println!("cargo:rerun-if-env-changed=BACKSPACE_UPDATE_BASE_URL");
    if let Ok(key) = std::env::var("TAURI_SIGNING_PUBLIC_KEY") {
        println!("cargo:rustc-env=BACKSPACE_UPDATE_PUBKEY={key}");
    }
    if let Ok(variant) = std::env::var("BACKSPACE_BUILD_VARIANT") {
        println!("cargo:rustc-env=BACKSPACE_BUILD_VARIANT={variant}");
    }
    let update_base = std::env::var("BACKSPACE_UPDATE_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            println!("cargo:warning=BACKSPACE_UPDATE_BASE_URL absent; utilisation de l'URL Gitea par défaut");
            DEFAULT_UPDATE_BASE_URL.to_owned()
        });
    let update_base = format!("{}/", update_base.trim_end_matches('/'));
    println!("cargo:rustc-env=BACKSPACE_UPDATE_ENDPOINT_STABLE={update_base}latest.json");
    println!("cargo:rustc-env=BACKSPACE_UPDATE_ENDPOINT_PREVIEW={update_base}latest-preview.json");

    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "app_version",
            "window_minimize",
            "window_toggle_maximize",
            "window_is_maximized",
            "window_close",
            "window_fullscreen",
            "is_fullscreen",
            "window_set_size",
            "window_set_position",
            "instance_url_get",
            "instance_url_set",
            "instance_url_clear",
            "auth_login",
            "auth_register",
            "auth_logout",
            "auth_restore",
            "session_status",
            "session_snapshot",
            "spaces_list",
            "spaces_create",
            "channels_list",
            "channel_list",
            "channels_create",
            "messages_list",
            "messages_send",
            "message_send",
            "messages_edit",
            "messages_delete",
            "dm_list",
            "dm_create",
            "dm_send",
            "presence_update",
            "send_notification",
            "update_check",
            "update_get_channel",
            "update_set_channel",
            "update_install",
        ]),
    ))
    .expect("échec de génération du manifeste de permissions Tauri");
}
