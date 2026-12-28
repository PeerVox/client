fn main() {
    // Les catégories Objective-C de libwebrtc disparaissent sans cela. L'option que pose
    // webrtc-sys ne vaut que pour lui, pas pour ce binaire.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-ObjC");
    }
}
