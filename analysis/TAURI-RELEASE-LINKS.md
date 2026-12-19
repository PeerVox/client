# Liens de releases amont sous Tauri

Date : 19/12/2026. Périmètre : `frontend/` uniquement (`src-tauri/` et `.gitea/` non touchés). Non commité (OpenCode).

## 1. Constat (où les liens apparaissent)

| Lien | Emplacement | Atteint sous Tauri ? |
|---|---|---|
| `RELEASES_URL` + liens de téléchargement des builds | `platform/desktopDownload.ts` → `DesktopDownloadPanel` | **Non** : `MobileSettingsScreen.tsx:59` et `UserSettings.tsx:210` n'affichent `DesktopDownloadPanel` que si `!isElectron()` ; sous Tauri `isElectron()` est vrai (bridge `window.backspace`) → c'est `DesktopPanel` qui s'affiche. Aucun changement de code nécessaire ; le comportement navigateur (offre de téléchargement) est conservé. |
| `window.open('…/releases/latest')` | `stores/updateStore.ts` `openDownloadPage` (bouton « Télécharger » de `DesktopPanel`) | **Oui, potentiellement** (repli quand l'hôte n'a pas `openReleasePage`, ce qui est le cas du bridge Tauri) → **masqué** |
| Lien « notes de version » | `projectHub/WhatsNewCard.tsx` via `projectLinks.releaseNotesUrl` | **Oui** (page Projet) → **masqué** |
| `projectLinks.ts` (dépôt, licence, sécurité, contributeurs, guide d'installation, insights) | cartes/pied de page du Project Hub | Oui, mais ce sont des pages de projet, pas des liens de releases/téléchargement : **inchangés** (décision : non demandés ; à revoir si le Project Hub doit disparaître sous Tauri) |

## 2. Modifications

- `stores/updateStore.ts` : `openDownloadPage` ne fait rien sous Tauri (`isTauriShell()`) ; Electron et navigateur inchangés.
- `projectHub/WhatsNewCard.tsx` : sous Tauri la carte garde la ligne de version, sans lien d'action.
- `desktopDownload.ts` et `projectLinks.ts` : **non modifiés** (constantes conservées pour le navigateur ; `RELEASES_URL` n'est jamais rendu sous Tauri).
- Aucun lien ne pointe vers `TheZwiss` ou `KriKrixs` **depuis une surface visible sous Tauri**, sauf les liens de projet du Project Hub (ci-dessus) et la doc télémétrie (`TelemetryPanel`, page d'administration d'instance).

## 3. Tests
- `MobileSettingsScreen.test.tsx` : +1 test Tauri (panneau natif, aucun lien « All releases » / « Download for Windows », aucun `a[href*="/releases"]`) ; test navigateur existant inchangé (il attend toujours l'URL amont : comportement navigateur voulu).
- `stores/updateStore.test.ts` : +2 (Electron : ouvre `/releases/latest` ; Tauri : n'ouvre rien).
- `projectHub/WhatsNewCard.test.tsx` (nouveau, 2 tests) : lien en navigateur ; aucun lien sous Tauri.

## 4. Contrôle du correctif vocal après la sync
`useLiveKit.ts` : `failedStage` (4 occurrences), log `[LiveKit] Voice join failed at stage "…"` et toast `voice:status.connectionFailed` présents ; `useLiveKit.localRow.test.ts` (+2 tests d'échec) et les 3 autres suites `useLiveKit.*` passent.

## 5. Résultats
`tsc --noEmit` OK ; `vitest run` complet : **351 fichiers passés / 351, 3547 tests passés, 1 todo** (`connect-src ws:`), 123 s ; `pnpm build` code 0 ; suites `useLiveKit.*` : 77 tests passés. `git diff 5d84922a -- frontend/src/hooks/useLiveKit.ts` : vide (fichier identique au commit intégré).

Note contrat Rust (précision reçue) : `Ready` porte `serde(flatten) extra` (test `ready_preserves_extra`), donc `dmPins`, `dmPinsUpdatedAt`, `unreadMentionCounts` sont tolérés ; `dm_pins_updated` est ignoré (`ServerEvent::Unknown`) sans rupture de protocole. Aucune action frontend requise.

## 6. Limites
Le Project Hub (liens vers GitHub) reste visible sous Tauri ; le retirer ou le rediriger vers le dépôt Gitea est une décision produit. Aucun test sur WebView réelle.

Vérifiez les références de code avant de vous y appuyer.
