# M0 — Audit du frontend upstream et préparation de la migration Tauri 2

Date : 18/12/2026. Source : `/home/ai/projects/backspace-upstream` @ `c3290e3c` (v1.12.0), lecture seule.
Méthode : lecture et comptages sur les sources. **Rien n'a été exécuté** : `cargo tauri`, `pnpm`, les
bibliothèques de développement WebKitGTK et un affichage sont absents de cette machine (`dpkg` ne
liste aucun paquet `webkit2gtk`/`libgtk-3-dev`). Les points « WebView » (§5) sont donc une analyse
statique, à confirmer sur machine.

## 0. Résumé et décisions à prendre

1. **Le client Electron ne embarque pas le frontend** : la fenêtre charge l'URL de l'instance
   (`main.ts:401-407`, `loadURL`), et le frontend est servi par le serveur. Le client web suppose donc
   « page = instance d'origine » (~20 usages de `window.location.origin/host`, §3). Embarquer le frontend
   dans Tauri (`tauri://localhost`) casse cette hypothèse ; charger l'instance dans la WebView
   (comme Electron) la préserve. **Décision n° 1** (§4) : option A (URL distante) ou B (frontend embarqué).
2. **Marque** : le nom « Backspace », le logo et les icônes sont des marques *non* concédées par
   l'AGPL ni par la licence commerciale (`NOTICE` « Icons and brand assets », `README.md:820`).
   Un binaire Tauri distribué sous ce nom/logo exige l'accord du titulaire ou un changement de marque.
   **Décision n° 2** (humaine/juridique).
3. **Écarts de comptage** : 399 fichiers `.tsx` dont 238 hors tests (pas 361) ; 323 fichiers de test
   `.ts/.tsx`. Chiffres au commit ci-dessus.
4. **Les trois vrais risques techniques** : partage d'écran avec sélecteur et audio système,
   raccourcis globaux (push-to-talk), et WebRTC/`getUserMedia` selon la WebView (§5). Le reste se porte
   par des plugins Tauri.
5. **Bonne nouvelle** : le frontend détecte déjà les API Electron optionnelles
   (`electron.d.ts` : « every call site must feature-detect »). Une couche `window.backspace` fournie par
   Tauri, avec un sous-ensemble d'API, suffit sans modifier les 36 fichiers concernés.

## 1. Cartographie du frontend (`packages/web/src`)

Lignes = hors tests. Les tests (323 fichiers) sont à rejouer tels quels (Vitest + jsdom).

| Zone | `.tsx` | Lignes | Rôle |
|---|---:|---:|---|
| `components/auth` | 2 | 932 | connexion, inscription |
| `components/layout` | 37 | 10 798 | rail d'espaces, barre de canaux, membres, **écrans mobiles** (`Mobile*`) |
| `components/chat` | 47 | 11 422 | liste de messages, composeur, embeds, réactions, amis, explorer |
| `components/modals` | 56 | 20 800 | paramètres (`settingsPanels/*`), invitations, admin, fédération |
| `components/voice` | 18 | 5 445 | salons vocaux, appels DM, partage d'écran, qualité de flux |
| `components/ui` | 29 | 4 260 | avatars, menus, modales, mise à jour (SW) |
| `components/{notifications,projectHub,telemetry}` | 23 | 2 562 | |
| `stores` (zustand) | — | 11 209 | état (29 fichiers), dont `instanceStore`, `voiceStore`, `updateStore` |
| `hooks` | — | 7 272 | dont `useWebSocket` (événements), `useLiveKit` (1 257 l.), `useKeybinds` |
| `utils` | — | 8 910 | dont `screenShare.ts` (1 188 l.) |
| `api/client.ts` | — | 1 015 | client REST ; `createApiClient(origin)` : `origin=''` → `/api` relatif |
| `audio` | — | 887 | `AudioManager` (Web Audio, `setSinkId`), détection de parole |
| `platform`, `i18n` | — | 1 288 | pont Electron, locales (de, en, pt, ru, zh) |

Pile : React 18, Vite 8, Tailwind 3, zustand, react-router 7, `livekit-client` 2.22,
`@livekit/components-react`, `@sapphi-red/web-noise-suppressor` (AudioWorklet + WASM), `idb`, `tus-js-client`,
`vite-plugin-pwa` (service worker Workbox, `registerType: 'prompt'`).

## 2. Surface Electron et équivalents Tauri 2

Pont : `contextBridge.exposeInMainWorld('backspace', …)` (`desktop/src/preload.ts`, 183 l.),
35 canaux IPC dans `desktop/src/main.ts` (1 546 l.) et 6 836 lignes TypeScript côté desktop.
Détection : `isElectron()` = `window.backspace !== undefined` (`platform/platform.ts`).

| Fonction (API `window.backspace`) | Électron | Équivalent Tauri 2 | Écart / risque |
|---|---|---|---|
| Contrôles de fenêtre `minimize/maximize/close`, barre de titre cachée + overlay | `BrowserWindow`, `titleBarStyle: hidden`, `titleBarOverlay` (32 px, `#0b0b10`) | `core:window:*`, `decorations`, `titleBarStyle: Overlay` (macOS) | Windows/Linux : pas d'overlay natif ; boutons à dessiner (CSS `data-tauri-drag-region`) |
| Notifications `showNotification`, `onNotificationClick`, badge | `Notification`, `app.setBadgeCount` | `tauri-plugin-notification` ; `Window::set_badge_count` | **Clic sur notification non reproductible sur desktop** (plugin sans `onAction` desktop) ; badge Windows = icône de superposition |
| Mise à jour (`getUpdateStatus`, `installUpdate`, `dismissUpdate`…) | `electron-updater` + machine à états maison (`updateStatus.ts`, `updateCapability.ts`) | `tauri-plugin-updater` | Signature minisign obligatoire ; la notion `capability: auto/manual/external` (macOS ad hoc) est à reconstruire |
| Lancement au démarrage | `setLoginItemSettings` | `tauri-plugin-autostart` | Détection « lancé masqué » à refaire |
| Liens profonds `onDeepLink`, instance unique | `setAsDefaultProtocolClient`, `requestSingleInstanceLock` | `tauri-plugin-deep-link` + `tauri-plugin-single-instance` | OK |
| Ouverture externe, politique de navigation, `/join/` interne (`setConnectedOrigins`, `onOpenInternalRoute`) | `shell.openExternal`, `will-navigate`, `setWindowOpenHandler` | `tauri-plugin-opener`, `on_navigation`, `on_new_window` | OK, à réécrire en Rust (`navigationPolicy.ts` est testé unitairement, logique à reprendre en Rust) |
| Choix d'instance (`get/set/clearInstanceUrl`, `instance-picker.html`) | fichier de config + page locale | store (`tauri-plugin-store`) + page locale | Seulement si option A |
| Langue des menus (`setLanguage`) | `l10n.ts` | menus Tauri | OK |
| Icône de barre système, menus | `Tray`, `Menu` | feature `tray-icon`, `Menu` | OK |
| Focus fenêtre `onWindowFocusChange` | `focus/blur` | événements fenêtre | OK |
| **Raccourcis globaux** `syncKeybinds`, `onKeybindAction`, portail (`keybind-portal-*`), accessibilité macOS | `uiohook-napi` (hook clavier **et souris**, appui/relâchement), portail XDG via `dbus-next` | `tauri-plugin-global-shortcut` (appui/relâchement, mais accélérateurs modificateur+touche seulement) ; crate `rdev`/`device_query` pour touches seules/souris ; `ashpd` pour le portail Wayland | **Écart fonctionnel** : push-to-talk sur une touche seule ou un bouton de souris demande du Rust natif ; Wayland via portail uniquement |
| Détection d'activité (jeux) `getCurrentActivity` | `activityDetector.ts` + `games.json` | crate `sysinfo` | Logique portable, source de données identique |
| **Partage d'écran** : `getScreenSources` (vignettes), `preselectScreenSource`, `onScreenShareSources`, `selectScreenSource`, mode de sélecteur | `desktopCapturer` + `session.setDisplayMediaRequestHandler` | Aucun équivalent dans wry/Tauri. Pistes : `getDisplayMedia` natif de la WebView (sélecteur du système) ; ou capture Rust (`xcap`) publiée via le SDK LiveKit Rust | **Risque majeur** (§5) ; le frontend a déjà un repli « getDisplayMedia sans présélection » |
| **Audio système** `getSystemAudioCapability`, `start/stopSystemAudio` | `@vencord/venmic` (PipeWire, Linux), `audio: 'loopback'` (Windows) | rien d'intégré ; PipeWire via crate dédiée ou sidecar | Fonction **optionnelle** (`?`) : absence tolérée par le frontend |
| Mode de récupération `getRecoveryState`, `recoveryAction`, `rendererReady` | `render-process-gone`, `app.getAppMetrics`, `recovery.html` | pas d'événement de crash de la WebView sur toutes les plateformes | Remplacer par un heartbeat renderer → Rust |
| Migration des données utilisateur, sandbox, fusibles | `userDataMigration.ts`, `@electron/fuses` | capacités Tauri (`capabilities/*.json`), CSP | Modèle de sécurité différent (§4) |

Fichiers du frontend qui touchent au pont (36, hors tests) : `App.tsx`, `main.tsx`, `NotificationController`,
`ScreenShareSetup`, `StreamQualityControls`, `VideoSection`, `KeybindsPanel`, `DesktopPanel`,
`UserSettings`, `MobileSettingsScreen`, `SpaceSidebar`, `ConnectedInstances`, `ProjectHub*`,
`utils/screenShare.ts`, `utils/systemAudioNote.ts`, `stores/{instanceStore,updateStore,voiceStore}`,
`hooks/{useKeybinds,useKeybindPortalStatus,useWebSocket}`, `platform/*`, `i18n/index.ts`.
Appels les plus fréquents : `startSystemAudio` (18), `stopSystemAudio` (17), `syncKeybinds`,
`rendererReady`, `preselectScreenSource`, `openReleasePage`, `dismissUpdate` (4 chacun).

## 3. Couplage « page = instance d'origine »

Relevé (hors tests) : `window.location.origin/host/hostname` dans `inviteParser.ts` (×2), `InviteModal`,
`JoinPage`, `ConnectAndJoinModal`, `FriendsPage` (`pseudo@hôte`), `AccountPanel` (`attachProof(hostname)`),
`ConnectedInstances`, `OuterSpaceSection`, `Message.tsx` (chemins d'uploads), `imageMenuItems`,
`DesktopPanel`. Le client REST de l'instance d'origine utilise `/api` **relatif**, les WebSockets `/ws`,
les fichiers `/uploads/…`.

Conséquence : en option B, `tauri://localhost` ferait pointer `/api`, `/ws` et `/uploads` vers les
ressources de l'application, et l'identité fédérée (`attach-proof`, invitations, `pseudo@hôte`)
serait fausse. Il faudrait introduire une « origine d'instance » explicite et la substituer aux ~20 usages.
CORS côté serveur n'est pas un obstacle (`index.ts:75`, `origin: true`).

## 4. Options d'intégration

| | A — WebView sur l'instance (parité Electron) | B — frontend embarqué |
|---|---|---|
| Principe | fenêtre Tauri naviguant vers `https://instance`, shim `window.backspace` injecté | `vite build` embarqué, API/WS vers l'instance choisie |
| Modifications du frontend | **aucune** (le shim imite `window.backspace`) | ~20 usages d'origine + `main.tsx`, PWA désactivée |
| Version frontend / serveur | toujours alignées (servies ensemble) | à synchroniser : un client embarqué plus ancien parle à un serveur plus récent |
| Service worker / PWA | fonctionne (origine HTTPS) | inutilisable sur `tauri://` (Windows/Linux), à retirer |
| Sécurité | **IPC exposé à du contenu distant** : exige `capabilities` avec `remote.urls` limité à l'instance, liste blanche stricte des commandes, aucune commande de fichier/shell ; CSP fournie par le serveur | surface IPC locale, plus simple à durcir |
| Hors ligne / instance injoignable | écran local de repli (comme `recovery.html`) | l'interface s'ouvre, la connexion échoue |
| Mobile (Tauri 2 iOS/Android) | possible (`WebviewUrl::External`) ; l'écran mobile est le même `Mobile*` | idem, mais App Store/Play exigent souvent un contenu embarqué |

**Recommandation** : option A pour desktop, car elle conserve l'expérience et le serveur reste source
de vérité ; à valider par un test d'intégrité de la capacité distante. Option B seulement si la
distribution mobile en magasin l'impose, au prix de la reprise du couplage d'origine.

Structure cible proposée (non créée : choix en attente) :

```
backspace-clientrs/
  frontend/            # sous-module ou copie épinglée de packages/web (AGPL, NOTICE conservé)
  src-tauri/           # Cargo (hors workspace actuel), tauri.conf.json, capabilities/, src/
    src/shim.ts        # → injecté : window.backspace = { platform, … } via invoke/listen
```
Remarque : placer `frontend/` *dans* `src-tauri/` (formulation de la mission) est déconseillé :
Tauri attend `src-tauri/` pour le Rust et surveille ce dossier ; le frontend vit à côté (`frontendDist`).
`src-tauri/` doit rester hors du workspace Cargo actuel pour ne pas modifier `Cargo.lock` ni imposer
les bibliothèques GTK/WebKit à `cargo test --workspace`.

## 5. Compatibilité WebView (analyse statique, non vérifiée)

Moteurs : WebView2 (Windows), WKWebView (macOS/iOS), WebKitGTK (Linux), WebView Android.
Fonctions du frontend qui en dépendent :

| Fonction | Usage | Risque |
|---|---|---|
| `RTCPeerConnection`, `getUserMedia` (LiveKit, `useLiveKit.ts`, `AudioManager`) | cœur de la voix/vidéo | **WebKitGTK** : WebRTC dépend de la compilation de la distribution et d'un gestionnaire de permissions ; à tester ; WKWebView exige les droits micro/caméra dans l'`Info.plist` ; Android : permissions `RECORD_AUDIO`/`CAMERA` + client de permission WebView |
| `getDisplayMedia` (`screenShare.ts`) | partage d'écran | WebView2 : sélecteur Edge ; WKWebView : support récent et partiel ; WebKitGTK : via portail PipeWire ; **aucun sélecteur personnalisé avec vignettes** |
| `AudioWorklet` + WASM (suppression de bruit) | micro | supporté partout en principe ; WASM threads/`SharedArrayBuffer` non utilisés (aucun usage trouvé) |
| `setSinkId` (sortie audio) | choix du haut-parleur | **absent de WebKit** (le code le tolère : « may not exist on Safari ») ; sélection de sortie perdue sur macOS/Linux/iOS |
| Service worker (Workbox) | PWA, mise à jour | OK en option A (origine HTTPS) ; KO en option B |
| `Notification` | repli web | WebKit : permission par origine ; le plugin Tauri prend le relais |
| IndexedDB (`idb`), `matchMedia`, `visualViewport` | stockage, responsive | OK |

Responsive : le basculement mobile/desktop repose sur `html[data-viewport="desktop"]` (variante Tailwind
`desktop:`), posé par `initializeInterfaceScale` selon la largeur de fenêtre (`platform/interfaceScale.ts`),
et sur `viewport-fit=cover` / `interactive-widget=resizes-content`. Il est indépendant d'Electron :
il se conserve tel quel dans une WebView Tauri, desktop ou mobile. Les écrans mobiles (`MobileShell`,
`MobileSpacesScreen`, `MobileVoiceFullScreen`…) sont déjà dans `components/layout`.
À vérifier sur appareil : `env(safe-area-inset-*)`, clavier virtuel, `--titlebar-inset` (barre de titre
masquée), gestes (`useSwipeGesture`).

## 6. Licence et conformité

- Code : AGPL-3.0-only, identique à ce dépôt (`license = "AGPL-3.0-only"`) : réutilisation permise,
  avec conservation des mentions de copyright et diffusion des sources aux utilisateurs
  (AGPL §13 : le frontend upstream affiche un lien vers les sources, `SourceCodeLink` ; à conserver).
- Polices DM Sans et Inter : SIL OFL (textes de licence dans `public/fonts/`), à joindre.
- Sons : « œuvres originales sous licence du projet » (`NOTICE`) : réutilisables.
- **Marque** : nom, logo, icônes exclus (§0.2). Le CLA ne concerne que les contributions à l'amont.
- Dépendances à auditer pour le binaire : `libvips` n'est pas dans le client ; côté Tauri, licences
  des plugins (MIT/Apache-2.0), WebKitGTK (LGPL), WebView2 (redistribuable Microsoft).

## 7. Plan proposé (après décisions n° 1 et n° 2)

1. **M1 — squelette** : `src-tauri/` hors workspace, fenêtre vers une instance de test, CSP et
   `capabilities` minimales ; vérifier `getUserMedia` + connexion LiveKit sur Linux/Windows/macOS.
2. **M2 — shim `window.backspace`** : fenêtre, notifications, badge, liens profonds, instance unique,
   ouverture externe, autostart, mise à jour ; les API absentes restent `undefined` (le frontend les tolère).
3. **M3 — médias** : partage d'écran (décision : `getDisplayMedia` natif d'abord), audio système,
   raccourcis globaux (PTT) en Rust.
4. **M4 — mobile** : Android puis iOS ; permissions, zones sûres, voix en arrière-plan.
5. **Tests** : rejouer les 323 fichiers Vitest du frontend inchangés ; ajouter des tests de contrat du
   shim (mêmes signatures que `electron.d.ts`) ; tests graphiques sur machine avec affichage.

## 8. Limites de cet audit

Aucune compilation, aucun lancement, aucune capture d'écran. Les affirmations sur WebKitGTK, WKWebView,
WebView2 et sur les plugins Tauri (clic de notification, badge, `remote.urls`) viennent de la
connaissance des projets, pas d'un essai ici : à confirmer avant de s'y engager. Les chiffres (fichiers,
lignes, canaux IPC) sont mesurés sur le dépôt upstream cité.
