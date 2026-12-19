# Correctifs CSP — M2

## Changements

Dans `src-tauri/tauri.conf.json`, la politique CSP a reçu les sources demandées par `analysis/M1-MEDIA-FIXES.md` §3 : `frame-src https:` pour les embeds distants, et `blob: data:` dans `connect-src` pour les connexions vers ces URL. Aucune autre directive ni aucun autre fichier source n'a été changé pour cette tâche.

## Validations locales

- `cargo check --manifest-path src-tauri/Cargo.toml --locked` : PASS.
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings` : PASS, aucune erreur ni warning Clippy.
- `npx --yes pnpm@10.34.3 --dir frontend build` : PASS (`tsc` et Vite ont terminé, code de sortie 0). Vite a affiché des avertissements existants de chunks volumineux/imports dynamiques et de config loader; ils n'ont pas fait échouer le build.
- Parsing de `src-tauri/tauri.conf.json` par Python `json` et assertions sur les deux directives : PASS.
- `git diff --check` : PASS.

Ces contrôles valident la compilation et la syntaxe de configuration, pas le comportement dans une WebView Windows.

## À valider sur WebView2 réel

- Chargement des embeds HTTPS (par exemple YouTube) dans une fenêtre Windows/Tauri.
- Requêtes `fetch` vers des URL `blob:` et `data:` utilisées par les parcours de copie/téléchargement d'image.
- Absence de blocage CSP observable dans la console WebView2 pour ces parcours.

Ces comportements n'ont pas encore été testés sur une machine Windows/WebView2 réelle.

Le worktree montre aussi des modifications dans `frontend/src/components/InstancePicker.tsx` et `InstancePicker.test.tsx`. Je ne les ai pas éditées; le build frontend n'est pas censé modifier ces sources. Je les laisse intactes.
