# Synchronisation du frontend avec la fork KriKrixs v1.13.0

Date : 19/12/2026. Rien n'est commité par moi (OpenCode). `src-tauri/`, `.gitea/`, serveur : non touchés.

## 1. Référence utilisée
- Dépôt : `KriKrixs/backspace` (clone lecture seule `/tmp/krikrixs/repo`), **commit `07afa6c8`**, « chore: release 1.13.0 », **2026-12-18**, tag **`v1.13.0`** (vérifié par `git log` / `git tag --contains`).
- Base de comparaison : `c3290e3c` (TheZwiss v1.12.0), ancêtre commun.

## 2. Méthode
Fusion à trois voies par fichier entre la base (`c3290e3c`), notre `frontend/` et la fork v1.13.0, sur les 114 fichiers de `packages/web` modifiés par la fork (79 M, 31 A, 3 D, 1 R) :
- **102 fichiers** où notre version était identique à la base : copie de la version fork (aucun correctif de notre côté perdu par construction) ;
- **8 fichiers** modifiés des deux côtés : fusion (`git merge-file`) puis résolution manuelle des conflits ;
- 3 fichiers supprimés par la fork (`DmUnreadBadge.tsx` + test, `notificationFilters.ts`) et 1 renommage de test (`notificationFilters.test.ts → messageAlerts.test.ts`) appliqués.
- Hors `packages/web` : `packages/shared` (3 fichiers) reporté dans `frontend/shared/`.

Note sur le message OpenCode (« shared et client.ts déjà identiques à v1.13.0 ») : dans l'**état commité (HEAD)** ce n'était pas le cas (`shared/src/types.ts`, `api/client.ts` = 1.12 ; `messageAlerts.ts` absent). Ils sont identiques à v1.13.0 **dans l'arbre de travail actuel, après ma synchronisation** (vérifié par `cmp`).

## 3. Fusions manuelles (nos correctifs conservés)
| Fichier | Résolution |
|---|---|
| `App.tsx` | nos modes de barre de titre conservés (`custom` → `TitleBar`, `electron` → nouvelle `TitleBarStrip` de la fork) ; `useFullscreenShortcut` conservé |
| `components/chat/ImagePreview.tsx` | notre `titleBarMode()` conservé + menu image de la fork (`buildImageMenuItems`, `usePortalContainer`) ; import `isElectron` devenu inutile retiré |
| `components/chat/ImagePreview.test.tsx` | mock `platform` étendu (`titleBarMode` + `isElectron`) ; tests de la fork conservés |
| `components/chat/Message.tsx` | imports des deux côtés (`homeOrigin` + `editableTarget`, `messageImagePreview`) |
| `utils/imageActions.ts` | imports des deux côtés (`homeOrigin` + `i18n`) |
| `package.json` | nom `@backspace/tauri-frontend` conservé, version `1.13.0`, `react-router-dom ^7.18.5` (le lockfile `pnpm-lock.yaml` mis à jour : 1 ligne) |
| `hooks/useLiveKit.ts`, `hooks/useWebSocket.ts` | fusion automatique sans conflit ; **notre correctif d'échec vocal (`failedStage`, toast, log) vérifié présent** |

Fichiers de nos correctifs **non modifiés** par la sync (vérifié `git diff HEAD`) : `platform/instanceRouting.ts`, `platform/tauriBridge.ts`, `main.tsx`, `InstancePicker.tsx`, `TitleBar.tsx`, `MobileScreenHeader.tsx`, `AudioManager.ts`, `JoinPage.tsx`, locales `desktop.json`.

## 4. Nouveautés intégrées (par fonctionnalité)
- **Voice channel enhancer** (chat d'appel et liste des membres en plein écran vocal, bascule du chat dans l'en-tête) : `layout/MainContent.tsx`, `layout/VoiceChatToggleButton.tsx`, `layout/MobileVoiceFullScreen.tsx`, `stores/uiStore.ts`, `utils/voiceActions.ts` (+ tests `MainContent.voiceChat`, `MobileVoiceFullScreen`).
- **Menu clic droit** : `utils/editableTarget.ts` (champs de texte : menu natif de la WebView laissé), `chat/Message.tsx`, `chat/ImagePreview.tsx`, `chat/messageImagePreview.ts`, `utils/imageActions.ts`, `chat/embeds/ImageEmbed.tsx`, `chat/AttachmentRenderer.tsx`, `chat/StickerMessage.tsx`.
- **Fusion de tuiles** (partageur sans caméra) : `voice/VoiceGrid.tsx`, `voice/StreamTile.tsx`, `voice/VoiceUser.tsx`, `voice/VoiceStatusBadges.tsx`, `voice/voiceMenuItems.tsx`.
- **Plein écran du flux depuis la tuile** : `voice/StreamTile.tsx`, `hooks/usePortalContainer.ts`, `hooks/useMacFullscreenInset.ts`, `layout/TitleBarStrip.tsx`, `chat/*Popover.tsx` (portails dans l'élément plein écran).
- **Notifications** : `NotificationController.tsx`, `PushController.tsx`, `platform/webPush.ts`, `platform/notifications.ts`, `public/push-sw.js`, `stores/desktopNotificationStore.ts`, `settingsPanels/NotificationsPanel.tsx`, `utils/alerts.ts`, `utils/notificationText.ts`, `utils/appBadge.ts`, `stores/unreadCountStore.ts`, `shared/src/messageAlerts.ts`.
- **Épingles DM / bulles de barre latérale** : `layout/SidebarDmBubbles.tsx`, `layout/dmPinMenu.tsx`, `layout/DmListItem.tsx`, `layout/SpaceSidebar.tsx`, `stores/dmSidebarPinStore.ts`, `utils/sidebarDmBubbles.ts`.
- **Divers** : `projectHub`, `UserProfileModal`, `TelemetryPanel`, `FriendRequestBadge`, locales `chat|settings|social|spaces` ×5 (`de en pt ru zh`), `api/client.ts` (routes dm-pins, push), `shared/src/types.ts`.
- Bump `ws`/`react-router` : `react-router-dom` reporté (frontend) ; `ws` est une dépendance serveur (non applicable).

## 5. Exclus et pourquoi
- Tout `packages/desktop` (Electron : fuses, electron-builder, menus natifs, badge, auto-update), CI et métadonnées de la fork : **on garde Tauri 2**.
- **URL de releases de la fork** (`RELEASES_URL` dans `platform/desktopDownload.ts`, lien de `stores/updateStore.ts`, `utils/projectLinks.ts`, doc `TelemetryPanel.tsx`) : **conservées telles que la fork les écrit (`KriKrixs/backspace`)**. J'avais d'abord remis `TheZwiss` pour les deux premières (consigne « ne pas porter les URL de releases fork »), mais cela casse un test de la fork (`MobileSettingsScreen.test.tsx`, offre de téléchargement) ; ces liens concernent l'offre de téléchargement des builds Electron amont, sans lien avec nos binaires Tauri. **Décision humaine** : pointer ces liens vers le dépôt Gitea du projet (ou masquer l'offre de téléchargement desktop sous Tauri), avec adaptation des tests.

## 6. Contrat REST / WS / LiveKit entre `c3290e3c` et `07afa6c8` (à signaler à Codex)
Diff de `packages/server/src` + `packages/shared` (lecture, serveur non modifié) :
- **LiveKit : aucun changement** (`routes/livekit.ts` identique ; la route `/api/livekit/token` et ses codes d'erreur sont inchangés). Les événements WS vocaux (`voice_join`, `voice_leave`, `voice_state_update`, `space_voice_state`) ne changent pas.
- **WS `ready`** : 3 champs **additifs** : `dmPins`, `dmPinsUpdatedAt`, `unreadMentionCounts`. Un client 1.13 face à un serveur 1.12 : champs absents tolérés (`undefined` géré par `unreadCountStore.hydrate` et `dmSidebarPinStore.merge`).
- **WS nouvel événement** `dm_pins_updated` (serveur → client).
- **REST nouveaux** : `PUT /api/users/@me/dm-pins` (le client avale un 404 d'un serveur antérieur, `dmSidebarPinStore.ts` `pushTo`), `GET /api/push/config`, `PUT|DELETE /api/push/subscriptions` (Web Push, VAPID).
- Serveur : migration `0032` (clé VAPID), dépendance `web-push`, déclencheurs push (messages, appels DM). **Aucun impact sur nos crates Rust tant que ceux-ci ne portent pas ces routes** : à vérifier par Codex si `crates/protocol|transport|core` modélisent le `ready` ou les événements (`dm_pins_updated`, `unreadMentionCounts`) — **divergence de contrat potentielle, non analysée côté Rust par moi**.
- **Web Push sous Tauri : inactif** par construction (`PushController` n'agit que hors `isElectron()` ; Tauri expose `window.backspace`) ; les notifications passent par `send_notification`. Aucun push en arrière-plan (cf. M3-1).

**Constat transmis par OpenCode/Codex (audit Rust)** : `crates/transport` n'a ni méthodes push/dm-pins, `crates/protocol` n'a ni DTO push ni `DmSidebarPinsState`, et `ServerEvent` range `dm_pins_updated` dans `Unknown` en jetant la charge utile (`crates/protocol/src/ws.rs:415-420,618`). **Précision ultérieure : `Ready` porte `serde(flatten) extra` (test `ready_preserves_extra`) : les trois champs additifs sont tolérés ; `dm_pins_updated` ignoré = pas de rupture.** **Impact sur ce frontend : nul à ce jour** — `api/client.ts` appelle ces routes en JS (`fetch` réécrit par `instanceRouting`) et `useWebSocket.ts` consomme `dm_pins_updated` directement ; le Rust n'est pas sur ce chemin. Il le deviendrait si le frontend passait un jour par les commandes Rust pour le WS/REST (alignement à faire par Codex après le packaging, hors de mon périmètre ; je n'ai rien changé côté Rust).

## 7. Vérifications (arbre de travail, non commité)
- `tsc --noEmit` : OK.
- `vitest run` complet : **350 fichiers passés / 350 ; 3542 tests passés, 1 todo** (`connect-src ws:`), 129 s (premier passage). Les bruits de pile « panel bug » dans la sortie viennent d'un test d'error boundary (attendu).
- `pnpm build` : code 0. `pnpm audit --prod` : aucune vulnérabilité connue.
- Seconde passe (après un essai de remise des URL de releases, annulé car il cassait 1 test) : **passe finale (état livré) : `tsc` OK ; `vitest run` 350 fichiers / 3542 tests passés, 1 todo ; `pnpm build` code 0.**

## 8. Limites honnêtes
- **Aucun test d'exécution réel** (WebView2/WebKit) des nouvelles fonctions (plein écran, fusion de tuiles, menus, chat d'appel) : validés uniquement par la suite jsdom de la fork + la nôtre.
- `useMacFullscreenInset` s'appuie sur `isElectronMac()` : sous Tauri, `platform` vient de l'UA ; sur macOS elle déclenche la marge de 70 px en plein écran (conçue pour Electron/macOS, non vérifiée avec les décorations Tauri) ; sur **iOS** l'UA vaut `darwin` (écart M3-4) → même marge.
- Les menus « champs texte » reposent sur le menu natif de la WebView : leur contenu (copier/coller) dépend de WebView2/WebKitGTK, non vérifié. La fork gère le menu des champs côté Electron (`packages/desktop`, non porté) : sous Tauri on obtient le menu natif par défaut.
- Instance de test 1.12.0 : le frontend 1.13 est compatible en lecture (champs additifs tolérés) mais les épingles DM (404) et le Web Push ne fonctionneront pas contre elle ; à confirmer sur l'instance.
- Fusion de 8 fichiers revue sur les zones en conflit ; les 102 copies sont des remplacements intégraux par la version fork sans relecture ligne à ligne.

Vérifiez les références de code avant de vous y appuyer.
