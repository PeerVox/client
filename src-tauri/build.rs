const DEFAULT_UPDATE_BASE_URL: &str =
    "https://raw.githubusercontent.com/PeerVox/client/update-manifests/";

/// Compile le module GStreamer `gst/` (Linux), embarqué ensuite dans l'application. Sans
/// en-têtes GStreamer, un fichier vide est produit et le shell démarre sans le correctif
/// (compilation de développement uniquement : une compilation release échoue).
fn build_gst_fix() {
    println!("cargo:rerun-if-changed=gst/src");
    println!("cargo:rerun-if-changed=gst/Cargo.toml");
    println!("cargo:rerun-if-changed=gst/Cargo.lock");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    const MODULE: &str = "libgstbsmidfix.so";
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    // Dossier de build séparé : celui du shell est verrouillé pendant ce script.
    let target = out.join("gst-target");
    let built = std::process::Command::new(std::env::var("CARGO").expect("CARGO"))
        .args(["build", "--release", "--locked"])
        .args(["--manifest-path", "gst/Cargo.toml", "--target-dir"])
        .arg(&target)
        // Posé par `cargo clippy` : le module doit être compilé, pas analysé.
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .status()
        .is_ok_and(|status| status.success())
        && std::fs::copy(target.join("release").join(MODULE), out.join(MODULE)).is_ok();
    if !built {
        // Une version publiée sans ce module serait muette sous Linux.
        assert!(
            std::env::var("PROFILE").as_deref() != Ok("release"),
            "correctif GStreamer non compilé (gstreamer-webrtc-1.0 requis)"
        );
        println!("cargo:warning=correctif GStreamer non compilé (gstreamer-webrtc-1.0 requis)");
        std::fs::write(out.join(MODULE), []).expect("écriture du module vide");
    }
}

fn main() {
    build_gst_fix();
    // Mise à jour automatique : la clé publique minisign et la variante de build
    // sont injectées à la compilation (jamais committées).
    println!("cargo:rerun-if-env-changed=TAURI_SIGNING_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=PEERVOX_BUILD_VARIANT");
    println!("cargo:rerun-if-env-changed=PEERVOX_UPDATE_BASE_URL");
    if let Ok(key) = std::env::var("TAURI_SIGNING_PUBLIC_KEY") {
        println!("cargo:rustc-env=PEERVOX_UPDATE_PUBKEY={key}");
    }
    if let Ok(variant) = std::env::var("PEERVOX_BUILD_VARIANT") {
        println!("cargo:rustc-env=PEERVOX_BUILD_VARIANT={variant}");
    }
    let update_base = std::env::var("PEERVOX_UPDATE_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            println!("cargo:warning=PEERVOX_UPDATE_BASE_URL absent; utilisation de l'URL GitHub par défaut");
            DEFAULT_UPDATE_BASE_URL.to_owned()
        });
    let update_base = format!("{}/", update_base.trim_end_matches('/'));
    println!("cargo:rustc-env=PEERVOX_UPDATE_ENDPOINT_STABLE={update_base}latest.json");
    println!("cargo:rustc-env=PEERVOX_UPDATE_ENDPOINT_PREVIEW={update_base}latest-preview.json");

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
            "diagnostics_log",
            "toggle_devtools",
        ]),
    ))
    .expect("échec de génération du manifeste de permissions Tauri");
}
