fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "app_version",
            "window_minimize",
            "window_toggle_maximize",
            "window_close",
            "instance_url_get",
            "instance_url_set",
            "instance_url_clear",
            "auth_login",
            "auth_register",
            "auth_logout",
            "auth_restore",
            "session_status",
            "spaces_list",
            "channels_list",
            "messages_list",
            "messages_send",
        ]),
    ))
    .expect("échec de génération du manifeste de permissions Tauri");
}
