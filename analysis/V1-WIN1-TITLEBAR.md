# WIN-1 — TitleBar desktop (frontend)

## Livré
- `frontend/src/components/layout/TitleBar.tsx` : réduire / maximiser-restaurer / fermer (contrôles à droite), zone de glisser `data-tauri-drag-region`, double-clic = maximiser/restaurer, F11 = plein écran, cibles 46×32 px, `aria-label` + `title` i18n (clés `desktop:window.*`, 5 langues), états hover/actif/focus, bouton fermer en rouge.
- `platform.ts` : `titleBarMode()` → `none` (navigateur, mobile, macOS) | `electron` (bande vide historique) | `custom` (Tauri Windows/Linux). `isMobileOs()`.
- `windowControls.ts` : unique point d'appel des commandes natives.
- `App.tsx`, `interfaceScale.ts` (`--titlebar-inset`), `ImagePreview.tsx` : utilisent `titleBarMode()`.

## Écart volontaire avec la consigne 6
Mobile détecté par l'OS (Android/iOS), pas par la largeur : le breakpoint mobile est 768 px alors que la fenêtre desktop a `minWidth: 720` ; un masquage par viewport priverait l'utilisateur de contrôles entre 720 et 768 px.

## Contrat attendu côté natif (Codex)
| Élément | État |
|---|---|
| `window_minimize`, `window_toggle_maximize`, `window_close` | existent |
| `window_fullscreen` (toggle) | en cours côté Codex, nom conforme |
| `window_is_maximized` → bool | **manquant** (repli : bascule locale) |
| Événement `backspace://window-maximized` (payload bool, à chaque changement, y compris snap/Aero) | **manquant** (repli : état lu après chaque clic) |
| Permission `core:window:allow-start-dragging` pour la fenêtre `main` | **manquante** — sans elle, `data-tauri-drag-region` ne déplace rien (Tauri 2 appelle `start_dragging`) ; contrairement à la spec §5, une permission est nécessaire |
| Ne PAS accorder `core:window:allow-internal-toggle-maximize` | sinon Tauri et la barre basculent tous deux au double-clic (aucun effet net) |
| macOS : `decorations` natives | la barre custom est masquée sur `darwin` (`NATIVE_DECORATION_PLATFORMS`) ; si Codex garde `decorations:false` sur macOS, retirer cette entrée |
| Redimensionnement F5, mémorisation F8, multi-écrans F9 | hors frontend (Codex) |

## Vérification
`tsc` OK ; `vitest` 336 fichiers, 3404 tests verts (+17 : TitleBar 8, titleBarMode 7, + ajustements) ; `pnpm build` OK. Contrôle de non-régression : retirer la garde `target === currentTarget` fait échouer le test de double-clic.

## NON VALIDÉ
Rendu, glisser, double-clic, plein écran et snap Windows dans une vraie WebView2/WebKitGTK : jamais exécutés. Les tests sont jsdom avec commandes simulées.
