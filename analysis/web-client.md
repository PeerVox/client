# Client web Backspace — cartographie architecturale et fonctionnelle

Source analysée : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Portée : `packages/web` (417 fichiers TS/TSX, ~93 400 lignes). Cartographie architecturale ciblée (pas ligne à ligne) ; le détail des contrats réseau est dans `protocol-rest.md` / `protocol-ws.md`.

## 1. Stack technique

| Brique | Version | Rôle |
|---|---|---|
| React | 18.3 | UI |
| Vite | 8.3 | build/dev (+ `vite-plugin-pwa`) |
| TypeScript | 5.7 | langage |
| Tailwind CSS | 3.4 | styling |
| Zustand | 5.0 | **state management global** (~40 stores) |
| react-router-dom | 7.18 | routing |
| i18next + react-i18next | 26.4 / 17 | i18n (de, en, pt, ru, zh) |
| livekit-client + @livekit/components-react | 2.22 / 2.9 | voix/vidéo/partage d'écran |
| tus-js-client | 4.3 | **uploads reprenables** (resumable) |
| idb | 8.0 | IndexedDB (cache/persistance locale) |
| react-markdown + remark-gfm + prism-react-renderer | — | rendu messages (markdown, code) |
| @emoji-mart/react | 1.2 | sélecteur d'emoji |
| @sapphi-red/web-noise-suppressor | 0.4 | suppression de bruit audio |

**Implication Rust** : c'est une SPA React. Un client Rust natif (Iced/egui) ne réutilise PAS ce code — il reproduit l'architecture fonctionnelle (stores → état, api client → couche réseau). Le choix du framework graphique est dans `rust-stack.md` (recommandation : Iced).

## 2. Routing (App.tsx)

- Routes : `/login`, `/register`, `/channels/:spaceId/:channelId?`, `/join/:inviteCode`, `/explore`, `/backspace`, `/` et `*` → `/channels/@me`.
- `ProtectedRoute` : redirige vers `/login` si pas de token (`authStore.token`).
- `AuthRedirect` : si déjà authentifié, redirige vers `redirect` (query) ou `/channels/@me`.
- `isElectron()` → titlebar native + `--titlebar-inset` ; `window.backspace.rendererReady()` au boot (ping main process).
- Composants globaux : `SwAutoUpdate` (PWA service worker update), `TelemetryAsk`, `ScreenShareSetup`.

## 3. Couche API (`api/client.ts`, 1015 lignes)

- Classe `BackspaceApiClient` ; fabrique `createApiClient(origin, getToken, onUnauthorized)`.
- **Un client par origin** (paramètre `origin`) — conception **fédération-aware** : le client peut parler à plusieurs instances (home + pairs). `getToken()` fournit le JWT ; `onUnauthorized` gère le 401 (logout/refresh).
- C'est le pont vers les 159 routes REST (voir `protocol-rest.md`). Le client web est **origin-aware** : les opérations DM/etc. routent vers l'instance propriétaire (cf. `getChannelOrigin`/`getOwnerInstanceForDm` dans la parité).

## 4. State management — les ~40 stores Zustand (architecture fonctionnelle)

Chaque store = un domaine fonctionnel. C'est la carte du client.

| Domaine | Stores | Fonction |
|---|---|---|
| **Auth/session** | `authStore` | token JWT, login/logout, session reset, status routing, true-home seed |
| **Instance/fédération** | `instanceStore`, `federationStore` | connexion instance, auto-reattach, failover, registry sync, remote credential, token resolver |
| **Chat/canaux** | `chatStore`, `composerStore`, `pendingMessageStore`, `pendingMessageRehydrate`, `channelPokeStore`, `unreadCountStore` | messages (load/edit/delete/reactions/reply), envoi, poke, non-lus |
| **DM** | `dmConversations`, `transferStore` | conversations DM 1-1/groupe, **transferts de fichiers** (upload/download) |
| **Espaces/découverte** | `spaceStore`, `spaceChannels`, `spaceMemberUpdates`, `directoryStore`, `exploreStore`, `discoverStore` | espaces, canaux, membres, annuaire, exploration, requêtes de join |
| **Social** | `socialStore` | amis, demandes (cross-instance) |
| **Voix/écran** | `voiceStore`, `screenShareSetupStore` | appels voix/vidéo LiveKit, PiP, setup partage d'écran |
| **UI/préférences** | `uiStore`, `interfaceScaleStore`, `keybindStore`, `contextMenuStore`, `settingsStore`, `notificationSettingsStore` | UI, échelle d'interface, keybinds, menu contextuel, paramètres, notifications |
| **Système** | `updateStore`, `activityStore`, `projectHubStore` | mises à jour (PWA/instance), activité/présence, project hub |

**Implication Rust** : ces stores deviennent l'état du core Rust. En Iced : `Document`/`State` + messages ; en Tauri : state géré + events. La separation domaine/domaine se traduit en modules Rust.

## 5. Couche plateforme (`platform/`)

- `clientKind.ts` / `platform.ts` : détection web vs desktop (Electron).
- `deepLink.ts` : gestion deep links `backspace://`.
- `notifications.ts` : notifications (web Push / desktop native).
- `interfaceScale.ts` : échelle d'interface.
- `desktopDownload.ts` : prompts de téléchargement du client desktop.
- `electron.d.ts` : types du pont `window.backspace` (preload).
- `activityBridge.ts` : pont activité renderer↔main.

**Implication Rust** : la détection web/desktop disparaît (client natif unique) ; deep links et notifications deviennent natifs (voir `desktop-native.md`).

## 6. Voix / vidéo / partage d'écran (`components/voice/`, `audio/`)

- `audio/AudioManager.ts`, `audio/SpeakingDetector.ts` : gestion audio, détection de parole.
- Composants voice : `VoiceControls`, `VoiceGrid`, `VoiceChannel`, `VoiceUser`, `StreamTile`, `PictureInPicture`, `ScreenShareSetup`, `GlobalAudioRenderer`, `SoundController`, `ConnectionInfoPopover`.
- Via **livekit-client** : tokens REST (`/api/livekit/token`), rooms, tracks. Le protocole signaling est dans `protocol-ws.md` / `docs/systems/voice.md`.

**Implication Rust** : SDK LiveKit Rust (`livekit` 0.13, cf. `rust-stack.md`) + capture audio/écran native (cpal, screencapture). Le partage d'écran exige les permiss OS (voir desktop).

## 7. Hooks (`hooks/`, ~30)

`useAuth`, `useLiveKit`, `useAudioDevices`, `useKeybinds`, `useNetworkStatus`, `useNotificationSettings`, `useFederationToasts`, `useEntityOverrides`, `useDmViewer`, `useActiveDmCall`, `useFileDropZone`, `useMobileRouteSync`, `useHomeInstanceInfo`, etc. Logique réutilisable branchée sur les stores.

## 8. i18n (`i18n/`, `locales/`)

- i18next, locales : **de, en, pt, ru, zh**.
- `errors.ts` : mapping des `ErrorCode` serveur → messages traduits (clé pour la UX).
- `formatters.ts`, `presence.ts`, `languages.ts`, `loader.ts`.

**Implication Rust** : reproduire l'i18n (crate `fluent` ou `i18n-embed`) + le mapping ErrorCode (déjà dans `protocol-rest.md`).

## 9. Composants (`components/`)

`auth` (Login/Register), `chat` (MessageList, MessageInput, etc.), `layout` (AppLayout, ChannelSidebar, MainContent), `modals` (space/instance settings), `notifications`, `projectHub`, `telemetry`, `ui`, `voice`. `AppLayout` (499 l.), `MainContent` (583 l.), `MessageList` (1446 l.) sont les gros composants.

## 10. Synthèse — ce que le client Rust doit reproduire

1. **Auth** : token JWT, login/register, session, routing protégé.
2. **État par domaine** : les ~40 stores → modules Rust (auth, instance/fédération, chat, DM, spaces, social, voice, UI, système).
3. **Client API origin-aware** : multi-instances (home + pairs), JWT Bearer, gestion 401.
4. **Fédération** : instanceStore/federationStore (connexion, failover, registry, credentials).
5. **Voix/vidéo** : LiveKit (token REST + signaling WS), capture audio/écran native.
6. **Uploads reprenables** : tus (le client Rust doit gérer tus ou l'équivalent).
7. **i18n** + mapping ErrorCode.
8. **Deep links, notifications, keybinds, activity** (natifs, cf. desktop).
9. **Cache local** : idb/IndexedDB → équivalent Rust (sqlite/redb ou cache fichier).

**AMBIGU** : la connexion WebSocket centrale n'est pas dans un fichier unique identifié ici (consommée par plusieurs composants) — le détail wire est dans `protocol-ws.md` (agent en cours). Le rendu markdown/emoji/stickers est détaillé côté composants, non cartographié ligne à ligne.

VERDICT: COMPLETE