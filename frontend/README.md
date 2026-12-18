# frontend/ — client web upstream embarqué dans Tauri 2

Copie de `packages/web` (+ `packages/shared` dans `shared/`) du dépôt upstream
Backspace v1.12.0 (`c3290e3c`), licence AGPL-3.0-only. Marque, logo et icônes :
non concédés par la licence (voir `analysis/M0-TAURI-AUDIT.md`).

Écarts par rapport à upstream (le reste est inchangé) :
- `package.json` : `@backspace/shared` en `link:./shared` (pas de workspace pnpm) ; `build` = `tsc && vite build` (le script `check-i18n` d'upstream n'est pas copié).
- `shared/tsconfig.json` : `tsconfig.base.json` copié localement.
- `vite.config.ts` : port 1420 fixe ; proxy `/api`, `/uploads`, `/ws` vers `BACKSPACE_INSTANCE_URL`.
- `src/platform/tauriBridge.ts` (+ test) : fournit `window.backspace` via `invoke()` dans une WebView Tauri ; importé en premier par `src/main.tsx`.

Commandes (pnpm 10 requis : `npx pnpm@10.34.3 …`) :
```
BACKSPACE_INSTANCE_URL=https://<instance> pnpm dev     # serveur de dev
pnpm typecheck && pnpm build
pnpm test                                              # 2 fichiers de tests upstream exigent scripts/ upstream (voir ci-dessous)
```
`src/build/precacheCheck.test.ts` et `src/i18n/check.test.ts` importent les `scripts/` racine d'upstream, non copiés : ils échouent ici.
