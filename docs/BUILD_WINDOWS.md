# Compilation Windows

Le build doit être lancé sur Windows x64 avec :

- Rust stable, `rustup` et la cible `x86_64-pc-windows-msvc` ;
- Visual Studio Build Tools avec la charge de travail **Desktop development with C++** (MSVC et Windows SDK) ;
- Node.js LTS et npm pour le build frontend déclenché par Tauri ;
- `cargo-tauri` v2 (`cargo install tauri-cli --version '^2'`) ;
- accès réseau lors du premier build, car Tauri peut télécharger ses outils de bundling.

WebView2 Runtime est requis sur les machines d'exécution. Il est normalement déjà présent sur Windows 10/11 et le bundle Tauri peut fournir son bootstrapper. Ce runtime n'est pas le compilateur WebView2 du poste de build.

Depuis la racine du dépôt, lancer `./scripts/build-windows.ps1` dans PowerShell. Le script vérifie les outils essentiels et produit les bundles de la cible `x86_64-pc-windows-msvc` sous `src-tauri/target/x86_64-pc-windows-msvc/release/bundle`. Le script ne signe pas les binaires.
