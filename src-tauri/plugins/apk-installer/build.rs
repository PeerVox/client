// Aucune commande exposée à la WebView : le plugin n'est appelé que depuis Rust.
fn main() {
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .build();
}
