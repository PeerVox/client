# RC13 — Régression des contrôles de fenêtre (retour testeur RC12 Windows)

## Verdict
**Cause racine non établie avec preuve.** Ce qui est prouvé est listé ci-dessous ; le repli obligatoire (décorations natives, barre custom masquée) est appliqué, conformément à la consigne « une fenêtre desktop ne doit jamais rester sans contrôles ».

## Preuves (exécutées)
1. **Artefact RC12 réel** téléchargé depuis la release Gitea (SHA-256 `2df30e2c…3203`, conforme à `SHA256SUMS`). L'exe contient les commandes `window_is_maximized`, `window_fullscreen`, la permission `allow-start-dragging` et l'événement `backspace://window-maximized` : le natif est présent.
2. **Rendu du frontend dans Chromium** (CDP, user-agent Windows, faux `__TAURI_INTERNALS__` injecté avant chargement, API simulée) : `window.backspace.platform = 'win32'`, `--titlebar-inset = 33px`, barre 1200×33 px, 3 boutons 46×32 px alignés à droite, libellé « Backspace » ; identique sur l'écran de connexion et après connexion. Donc la détection (`titleBarMode()`), l'ordre d'import (le bridge s'installe avant `initializeInterfaceScale`), la hauteur et le CSS sont corrects **dans ce moteur**.
3. **Défaut réel trouvé et corrigé** : l'écran de choix d'instance (`InstancePicker`, premier lancement et après « Changer d'instance ») n'avait **aucune** barre de titre alors que la fenêtre n'a pas de décorations → fenêtre sans contrôle. Corrigé dans `main.tsx` (et `InstancePicker.tsx`, hauteur via `--app-vh`).
4. **Piège natif trouvé** : `src-tauri/src/window.rs::configure_native_decorations` forçait `set_decorations(false)` sur Windows/Linux au démarrage. Passer seulement `decorations:true` dans `tauri.conf.json` aurait été annulé. Les deux sont maintenant à `true`.

## Non prouvé (honnêteté)
- Le contenu JS embarqué dans l'exe RC12 n'a pas pu être extrait : les assets sont compressés en brotli sans index ; un balayage brute-force Python a été abandonné (trop lent). Le hash CSS de l'exe (`index-DwFG6eCX.css`) est identique à celui d'un build local contenant le `TitleBar`, le hash JS diffère (non conclusif).
- Aucun test dans WebView2 réel : la barre vide du testeur n'a pas été reproduite. Hypothèses restantes non vérifiées : comportement propre à WebView2/Tauri (capacités, initialisation), ou écran vu par le testeur (sélecteur d'instance sans barre, cf. point 3).

## Correctif appliqué (repli)
- `src-tauri/tauri.conf.json` : `decorations: true`.
- `src-tauri/src/window.rs` : `set_decorations(true)` sur toutes les plateformes desktop.
- `frontend/src/platform/platform.ts` : `CUSTOM_TITLE_BAR_ENABLED = false` → `titleBarMode()` renvoie `none` sous Tauri (aucun doublon de contrôles) ; `TitleBar` conservé, réactivable.
- Tests : `titleBarMode.test.ts` mis à jour (aucune barre sous Tauri win32/linux/darwin, mobile exclu).

## Vérifications
`tsc` OK ; `vitest` 336 fichiers / 3405 tests verts ; `pnpm build` OK ; `cargo fmt --check` OK ; `cargo xwin build --release --locked` de `src-tauri` : EXIT=0. Capacité `window-drag` désormais inutile (barre custom inactive) : à retirer ou laisser, au choix de Codex.

## À valider sur Windows (RC13)
Chrome natif visible (réduire/maximiser/fermer, déplacer, redimensionner, ancrage), aucune barre custom en doublon, écran de choix d'instance avec contrôles, F11.

## Dépendances cacheables (CI, à transmettre à Codex — aucun workflow modifié ici)
| Élément | Clé de cache conseillée | Taille locale |
|---|---|---|
| pnpm store (`pnpm store path`) | hash `frontend/pnpm-lock.yaml` | ~270 Mo |
| `~/.cargo/registry` + `~/.cargo/git` | hash `Cargo.lock` + `src-tauri/Cargo.lock` | ~2 Go |
| `~/.cache/cargo-xwin` (SDK/CRT MSVC, ~51 s de téléchargement) | version cargo-xwin | ~5,9 Go (à vérifier : taille CI) |
| `~/.cargo/bin/cargo-xwin`, `cargo-audit` (compilation longue) | version outil | ~11 Mo / 24 Mo |
| `target/` (workspace) et `src-tauri/target/` | hash des deux `Cargo.lock` + rustc | volumineux ; à borner |
| Paquets système (apt/apk) | image runner | — |
`frontend/node_modules` : inutile avec le store pnpm.
