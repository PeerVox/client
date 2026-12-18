# WIN-2 — Gestion native des fenêtres

## Implémentation

- `window.rs` persiste largeur, hauteur, position et facteur DPI dans `app_config_dir/window-state.json`; les événements move/resize sont regroupés par debounce et sauvegardés avant fermeture. À la restauration, le moniteur contenant la position sauvegardée est choisi, avec repli sur le moniteur principal; la taille est adaptée au facteur DPI et clampée à la zone de travail.
- Les fenêtres Windows/Linux restent sans décorations; macOS réactive les décorations natives au setup, ce qui conserve les traffic lights. Le fichier Tauri garde `decorations: false` par défaut.
- Les commandes de taille et position utilisent des valeurs bornées et une géométrie clampée. Les permissions natives restent sur la capability `main` uniquement.

## Contrat IPC à brancher dans l’UI

| Commande / événement | Signature et usage |
|---|---|
| `window_minimize` | `invoke('window_minimize')` — réduit la fenêtre. |
| `window_toggle_maximize` | `invoke('window_toggle_maximize')` — maximise/restaure. |
| `window_is_maximized` | `invoke('window_is_maximized') -> Promise<boolean>` — état initial et resynchronisation. |
| `window_close` | `invoke('window_close')` — ferme la fenêtre. |
| `window_fullscreen` | `invoke('window_fullscreen') -> Promise<boolean>` — bascule et retourne le nouvel état. |
| `is_fullscreen` | `invoke('is_fullscreen') -> Promise<boolean>` — lit l’état courant. |
| `window_set_size` | `invoke('window_set_size', { width, height })`; dimensions logiques, largeur 720–16384 et hauteur 480–16384, clampées à l’écran. |
| `window_set_position` | `invoke('window_set_position', { x, y })`; coordonnées physiques du bureau, clampées à la zone de travail choisie. |
| `backspace://window-maximized` | événement Tauri avec payload `boolean`, émis lors des transitions détectées via resize/move, y compris les changements de taille de type snap. |

La capability `default` ne cible que `main`. Une capability `window-drag` distincte autorise `core:window:allow-start-dragging` uniquement sur `main` pour Windows/Linux. `core:window:allow-internal-toggle-maximize` n’est pas accordée. `data-tauri-drag-region` est le contrat de glissement; l’UI doit lire `window_is_maximized` au montage et écouter l’événement pour maintenir son état. La barre custom reste masquée sur macOS; Windows/Linux l’utilisent.

## Vérifications

- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` : OK.
- `cargo xwin build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --release --locked` : OK, PE32+ Windows x64 produit. LLD émet des avertissements non bloquants sur les PDB du CRT absents.
- `cargo xwin clippy --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --all-targets --locked -- -D warnings` : OK.
- `cargo xwin test --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --no-run --locked` : OK; les exécutables de test Windows, y compris les tests geometry/persistence, sont compilés mais ne sont pas exécutés sur cette VM.
- `cargo test --manifest-path src-tauri/Cargo.toml window::tests --no-fail-fast` : bloqué avant compilation des tests par les dépendances système Linux absentes `gio-2.0`, `glib-2.0`, `gobject-2.0` et `gdk-3.0`. Aucun paquet système n’a été installé.
- Aucun écran Xvfb/WebKitGTK fonctionnel n’est disponible ici; aucune interaction réelle de fenêtre n’a été exercée.

## Matrice honnête

| Plateforme | Statut |
|---|---|
| Windows x64 | Compilation croisée validée; exécution F1–F9 sur Windows réel **NON VALIDÉE**. |
| Windows ARM64 | **NON VALIDÉE**. |
| Linux AMD64 | Tests/runtime bloqués par GTK/WebKitGTK et absence de Xvfb; **NON VALIDÉE**. |
| Linux ARM64 | **NON VALIDÉE**. |
| macOS Intel / Apple Silicon | Code `cfg(target_os = "macos")` présent; build et traffic lights natifs **NON VALIDÉS**. |
| Android / iOS | Pas de contrôles desktop ajoutés au setup; tests mobiles **NON VALIDÉS**, hors étape M3. |

Fichiers modifiés : `src-tauri/src/window.rs`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/permissions/app.toml`, `src-tauri/capabilities/default.json`, `src-tauri/capabilities/window-drag.json`, ce rapport. Aucun fichier frontend n’a été modifié par Codex; aucun commit n’a été créé.

VERDICT: PROBLEMS (tests Rust non exécutés et comportement natif réel non validé; seul le build/clippy Windows x64 croisé est confirmé)
