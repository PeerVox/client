# frontend/ — client web upstream embarqué dans Tauri 2

**Amont principal : https://github.com/PeerVox/PeerVox.** Le commit synchronisé est noté dans
`UPSTREAM` ; pour suivre les changements côté client, lancer `cargo xtask sync-upstream` (mode d'emploi : `../xtask/src/sync.rs`).

Historique : copie de `packages/web` (+ `packages/shared` dans `shared/`) du dépôt d'origine
Backspace v1.12.0 (`c3290e3c`), licence AGPL-3.0-only. Marque, logo et icônes :
non concédés par la licence (voir `analysis/M0-TAURI-AUDIT.md`).

Écarts par rapport à upstream (le reste est inchangé) :
- `package.json` : `@peervox/shared` en `link:./shared` (pas de workspace pnpm) ; `build` = `tsc && vite build` (le script `check-i18n` d'upstream n'est pas copié).
- `shared/tsconfig.json` : `tsconfig.base.json` copié localement.
- `vite.config.ts` : port 1420 fixe ; proxy `/api`, `/uploads`, `/ws` vers `PEERVOX_INSTANCE_URL`.
- `src/platform/tauriBridge.ts` (+ test) : fournit `window.peervox` via `invoke()` dans une WebView Tauri ; importé en premier par `src/main.tsx`.

Commandes (pnpm 10 requis : `npx pnpm@10.34.3 …`) :
```
PEERVOX_INSTANCE_URL=https://<instance> pnpm dev     # serveur de dev
pnpm typecheck && pnpm build
pnpm test                                              # 2 fichiers de tests upstream exigent scripts/ upstream (voir ci-dessous)
```
`src/build/precacheCheck.test.ts` et `src/i18n/check.test.ts` importent les `scripts/` racine d'upstream, non copiés : ils échouent ici.

## Instance et pont Tauri (M1)
- `src/platform/instanceRouting.ts` : en Tauri, réécrit `/api`, `/uploads`, `/ws` (fetch, XHR, WebSocket, `src` des img/video/audio/source) vers l'instance configurée (`instance_url_get`). Limite connue : ~20 usages de `window.location.origin/host` comme identité d'instance (invitations, fédération) ne sont pas réécrits.
- `src/components/InstancePicker.tsx` : écran du premier lancement (aucune instance) ; `src/main.tsx` attend `bootInstance()` avant le rendu.
- `nativeApi` (tauriBridge.ts) : wrappers typés des commandes `auth_*`, `session_status`, `spaces_list`, `channels_list`, `messages_*` et des événements `peervox://session-restored` / `session-restore-unavailable`. Pas encore branchés à l'UI, qui parle REST à l'instance avec son propre jeton.
