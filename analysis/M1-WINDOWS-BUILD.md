# M1 — Build Windows x64

- `rustup target add x86_64-pc-windows-msvc` : succès.
- `cargo install cargo-xwin --locked` : succès, `cargo-xwin 0.25.0`.
- `npx --yes pnpm@10.34.3 --dir frontend build` : succès; `frontend/dist` présent. Avertissements Vite de découpage/imports seulement.
- `CARGO_BUILD_JOBS=4 cargo xwin build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --release` : succès (exit 0), après ajout du `icon.ico` dérivé de l’icône frontend et préparation d’alias utilisateur Clang/LLD sans sudo. Aucune dépendance Rust n’a été changée.
- Les deux premiers essais se sont arrêtés dans `aws-lc-sys` faute de compilateur trouvable; conformément à la règle des deux échecs, backend/outil Clang puis `PATH` ont été corrigés. Un essai suivant a révélé l’icône ICO manquante, corrigée avant le build final.

Artefact : `src-tauri/target/x86_64-pc-windows-msvc/release/backspace-tauri.exe` — PE32+ GUI x86-64, 15 656 448 octets. SHA-256 : `330cb75b612df4240082b7797bf42fc46e1018ce8df1489a7867cfbe59255b00`.

Le binaire n’a pas été exécuté sur Windows (ni sous Wine); fonctionnement runtime/WebView2 non validé. Les avertissements LLD concernant les PDB du CRT sont non bloquants. Aucun bundle MSI/NSIS ni signature n’a été produit par `cargo xwin build`.

VERDICT: COMPLETE (binaire Windows x64 compilé; exécution Windows à valider)
