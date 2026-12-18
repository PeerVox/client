# M1 — Audit des chemins médias du frontend porté (Tauri 2)

Base : `frontend/` @ `cecf760`. Analyse statique du code + tests headless (jsdom, API média simulées). **Rien n'a été exécuté dans une WebView réelle** (WebView2, WebKitGTK absents de l'hôte). Les contraintes « connues » des WebView ci-dessous viennent de la connaissance générale de ces moteurs et de Tauri/wry, **pas d'un essai ici** : elles sont marquées *(à vérifier)*.

## 0. Constat structurel : le frontend se croit sous Electron
Le bridge définit `window.backspace`, donc `isElectron()` est vrai. Conséquences pour les médias :
- `ScreenShareSetup.tsx` : sans `getScreenSharePickerMode` ni `getScreenSources`, `pickerMode` passe à `'app'` et `canListSources` reste faux (l.238-239, l.88-89). Le flux tombe directement sur `getDisplayMedia` : **c'est le sélecteur natif de la WebView qui s'affiche**, pas la grille de vignettes Electron. Aucun blocage (vérifié par test : `tauriMedia.test.ts`).
- `systemAudioSource.ts` / `screenShare.ts:648` : sans `startSystemAudio` / `preselectScreenSource`, l'audio système exclu de l'application et l'ajout d'audio différé sont **désactivés** (`acquireAppExcludedSystemAudio()` → `null`, `canAddScreenShareAudioLater` → `false`). Testé.
- `voiceStore.ts:311,909` : `shareAudio` vaut par défaut `!isElectron()`, soit **faux** sous Tauri. Or WebView2 (Chromium) sait capter l'audio via `getDisplayMedia({audio:true})` (case du sélecteur système). La valeur par défaut masque donc une capacité *(à vérifier)*. Piste : adapter ce défaut dans `voiceStore` si WebView2 le confirme (modification de store upstream, à décider).
- Raccourcis globaux (PTT) : `syncKeybinds` renvoie `false` ; `useKeybinds` retombe sur les raccourcis dans la fenêtre (`setupWebFallback`). **Pas de push-to-talk fenêtre non focalisée.** Testé.

## 1. Inventaire des chemins médias

| # | Chemin | Où | Contrainte Tauri / WebView |
|---|---|---|---|
| 1 | **LiveKit / WebRTC** : `new Room({ adaptiveStream, dynacast, publishDefaults: { videoCodec:'h264', simulcast:true } })`, jeton via `/api/livekit/token` (REST) puis connexion WebSocket à l'`url` renvoyée | `hooks/useLiveKit.ts:815` | `connect-src` doit autoriser `wss:` (OK) ; une `url` LiveKit en `ws://` est bloquée (https-only V1). WebRTC/ICE/TURN ne sont pas régis par la CSP. **H264 par défaut** : le support H264 de WebKitGTK dépend des plugins GStreamer installés *(à vérifier)* ; WebView2 le gère. |
| 2 | **Micro** : `getUserMedia({audio})` avec contraintes (écho, bruit, gain), changement de périphérique | `audio/AudioManager.ts:293`, `hooks/useAudioDevices.ts:163`, `hooks/useLiveKit.ts:625,913` (sondes) | WebView2 : invite de permission gérée par l'hôte (autorisée par défaut pour le contexte sécurisé Tauri ?) *(à vérifier)*. WebKitGTK : nécessite que le réglage média (`enable-media-stream`) soit actif et que le gestionnaire `permission-request` de wry autorise `UserMediaPermissionRequest` *(à vérifier, côté Rust)*. macOS : `NSMicrophoneUsageDescription` + entitlement audio-input ; Android : `RECORD_AUDIO` + `WebChromeClient.onPermissionRequest` ; iOS : description d'usage. |
| 3 | **Caméra** : `getUserMedia({video})`, aperçu avant appel | `settingsPanels/VideoSection.tsx:327,387`, `voice/MobileVoiceJoinSheet.tsx:265,347` | Idem micro (+ `NSCameraUsageDescription`, `CAMERA`). Aperçu via `video.srcObject` : pas de CSP `media-src` pour un `MediaStream`. |
| 4 | **Énumération et permissions** : `enumerateDevices`, `navigator.permissions.query({name:'microphone'/'camera'})` | `AppLayout.tsx:138-201`, `useAudioDevices.ts:74,122`, `VideoSection.tsx:190-233`, `voiceStore.ts:549` | Les libellés des périphériques sont vides tant qu'aucun `getUserMedia` n'a réussi (comportement standard). `permissions.query` pour `camera/microphone` n'est pas implémenté partout (WebKit) : le code le garde déjà (`typeof query !== 'function'`). |
| 5 | **Partage d'écran** : `getDisplayMedia` (contraintes bitrate/fps/codec), prévisualisation puis publication | `utils/screenShare.ts:357,754`, `ScreenShareSetup.tsx` | WebView2 : sélecteur Chromium natif *(à vérifier)*. WebKitGTK : `getDisplayMedia` dépend de la version, de PipeWire et du portail xdg *(à vérifier ; risque élevé)*. WKWebView/Android/iOS : support limité ou absent *(à vérifier)*. Sans grille de sources ni audio système exclu (voir §0). Annulation : `NotAllowedError`/`AbortError` traitées comme annulation (`isCaptureCancellation`, testé). |
| 6 | **Audio système exclu de l'application** (PipeWire, Electron) | `utils/systemAudioSource.ts` | **Aucun équivalent Tauri** (audit M0). Désactivé proprement (§0). |
| 7 | **Suppresseur de bruit RNNoise** : `audioWorklet.addModule(rnnoiseWorklet.js?url)`, `rnnoise.wasm` / `rnnoise_simd.wasm` | `audio/AudioManager.ts:1-4,440` | CSP : `script-src 'self' 'wasm-unsafe-eval'` requis (présent). Les fichiers sont des assets du bundle (`'self'`). `AudioWorklet` : supporté par WebView2 ; WebKitGTK/WKWebView récents *(à vérifier)*. |
| 8 | **Sons d'interface** : `fetch('/sounds/<nom>.ogg')` + `decodeAudioData` | `AudioManager.ts:174` | Chemin non-instance (`/sounds` non réécrit par `instanceRouting`) : servi par les assets Tauri (`'self'`). Décodage **OGG/Vorbis** : non supporté par WKWebView/Safari *(à vérifier)* → possibles sons muets sur macOS/iOS. |
| 9 | **Sortie audio** : `setSinkId` sur `AudioContext` / éléments média | `AudioManager.ts:135`, `AudioOutputSection.tsx:23,94`, `AppLayout.tsx:193` | Déjà gardé (`'setSinkId' in …`) ; absent de WebKit : choix de sortie désactivé. |
| 10 | **Lecture de pistes distantes** : `audio.srcObject = new MediaStream([track])`, vidéo `StreamTile`, `VoiceUser` | `hooks/useAudioTrackPlayer.ts:68`, `voice/StreamTile.tsx`, `voice/VoiceUser.tsx` | Autoplay : politique de la WebView ; l'`AudioContext` est repris au geste utilisateur (déjà géré en amont). |
| 11 | **Picture-in-Picture** (composant `PictureInPicture.tsx`, `data-pip-obstacle`) | `components/voice/PictureInPicture.tsx` | Implémentation interne (pas d'API `requestPictureInPicture` détectée) : pas de contrainte WebView connue. |
| 12 | **Worker WebSocket (heartbeat)** : `new Worker(URL.createObjectURL(blob))` | `hooks/useWebSocket.ts:103` | CSP : `worker-src blob:` requis (présent, y compris dans le `<meta>` d'`index.html`). |
| 13 | **Médias distants dans les messages** : `<img>`, `<video>`, `<audio>` vers `/api/uploads/…` ; `new Image()` (`colorExtractor`, `cropImage`, `imageActions`) | `components/chat/AttachmentRenderer.tsx`, `utils/colorExtractor.ts:28-34`, etc. | Réécrits par `instanceRouting` (attribut **et** propriété `src`, voir §4). `colorExtractor` lit les pixels (`crossOrigin='anonymous'`) : exige un CORS correct sur `/uploads` (le serveur répond en CORS réfléchi). |
| 14 | **Embeds iframe** (YouTube, etc.) | `chat/embeds/VideoEmbed.tsx:40`, `RichEmbed.tsx:36` (`sandbox`, `allow="autoplay; …; picture-in-picture"`) | **Bloqués par la CSP actuelle** (voir §2). |
| 15 | **Enregistrements audio** (`MediaRecorder`, messages vocaux) | — | **Aucun** dans le frontend porté (recherche `MediaRecorder` vide). Rien à migrer. |
| 16 | **Fichiers** : `fetch(blob:/data:)`, `URL.createObjectURL`, téléchargements | `utils/imageActions.ts:54`, `chat/imageMenuItems.tsx:29` | `connect-src` doit couvrir `blob:`/`data:` pour `fetch()` (voir §2). |

## 2. CSP courante vs besoins
CSP actuelle : `default-src 'self'; connect-src 'self' ipc: http://ipc.localhost https: wss:; img-src 'self' asset: http://asset.localhost https: data: blob:; media-src 'self' https: blob: data:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; object-src 'none'; base-uri 'self'`.

| Besoin | Statut | Proposition (à appliquer par Codex, `tauri.conf.json` non modifié) |
|---|---|---|
| `media-src` `blob:`, `https:`, `data:` (uploads, aperçus) | OK | — |
| `worker-src blob:` (heartbeat) | OK | — |
| `script-src 'wasm-unsafe-eval'` (RNNoise) | OK | — |
| `connect-src wss: https:` (LiveKit, WebSocket) | OK | — |
| **`frame-src`** pour les embeds iframe | **Manquant** : sans directive, `default-src 'self'` s'applique et bloque toute iframe externe | Ajouter `frame-src https:` (suffisant : les embeds sont en https ; durcir par liste de fournisseurs si une revue sécurité le demande). Les iframes sont déjà `sandbox`. |
| **`connect-src blob: data:`** pour `fetch()` d'URL blob/data (copie/téléchargement d'image) | **Manquant** *(à vérifier : `fetch(blob:)` est rattaché à `connect-src`)* | Ajouter `blob: data:` à `connect-src`. |
| Instance en `http://` / LiveKit `ws://` | Bloqué volontairement (V1 https-only, `M1-FRONTEND-CSP.md`) | Aucun changement. |
| `media-src` pour sons : `fetch('/sounds/…')` | Couvert par `connect-src 'self'` | — |

## 3. Tests ajoutés (`frontend/src/platform/`)
- `tauriMedia.test.ts` (8) : bridge Tauri sans API média Electron ; `syncKeybinds` → `false` ; `acquireAppExcludedSystemAudio` → `null` ; `canAddScreenShareAudioLater` → `false` ; `stageScreenCapture` capte via `getDisplayMedia` simulé ; `NotSupportedError` sans `getDisplayMedia` ; classification annulation vs panne ; propagation d'un refus de permission.
- `tauriCsp.test.ts` (5 + 2 `todo`) : lit `src-tauri/tauri.conf.json` en lecture seule et vérifie les directives dont dépendent les médias ; les deux besoins manquants (§2) sont des `it.todo`.
- `instanceRouting.test.ts` (+1) : réécriture de `img.src`, `audio.src`, `setAttribute('src')` ; `/sounds/…` non réécrit.
- Déjà présents upstream (non touchés) : `screenShare*.test.ts`, `systemAudioSource.test.ts`, `voice.*.test.ts`, etc.

## 4. Correctif frontend apporté pendant l'audit
`instanceRouting.ts` ne réécrivait que `setAttribute('src')`. Les affectations de **propriété** (`img.src = …`, `new Image().src = …`, `audio.src = …`) n'étaient pas réécrites : `colorExtractor` (couleurs de bannière d'espace) aurait demandé `tauri://localhost/api/uploads/…`. Corrigé en enveloppant le setter `src` de `HTMLImageElement`, `HTMLMediaElement` et `HTMLSourceElement` (testé).

## 5. Besoins Rust-side (pour Codex ; non touchés)
1. **Permissions média, par plateforme :**
   - *Linux (WebKitGTK)* : activer le flux média (`enable-media-stream`, WebRTC) et répondre aux `permission-request` (micro, caméra, capture d'écran) ; sinon `getUserMedia` échoue.
   - *Windows (WebView2)* : vérifier la politique de permission (`PermissionRequested`) ; la gestion par défaut peut afficher une invite.
   - *macOS* : clés `Info.plist` (`NSMicrophoneUsageDescription`, `NSCameraUsageDescription`) et entitlements (audio-input, camera) ; autorisation d'enregistrement d'écran pour la capture.
   - *Android* : `RECORD_AUDIO`, `CAMERA`, `MODIFY_AUDIO_SETTINGS` + `onPermissionRequest` ; *iOS* : descriptions d'usage.
   Tout cela *(à vérifier)* : je n'ai aucun moyen de l'éprouver ici.
2. **CSP** : `frame-src https:` et `connect-src … blob: data:` (§2).
3. **Plugins** : aucun plugin Tauri officiel ne couvre la capture/permissions média. Le partage d'écran sous WebKitGTK/WKWebView peut exiger une implémentation native (portail xdg + PipeWire) ; audio système et vignettes de sources : pas d'équivalent (audit M0). À prévoir comme travaux Rust distincts si le partage d'écran est requis hors WebView2.
4. **Raccourcis globaux PTT** : pas de plugin couvrant touche seule / bouton souris (audit M0) ; `syncKeybinds` renvoie `false` en attendant.
5. **Codecs** : confirmer H264 / VP9 / OGG sur WebKitGTK (GStreamer) et WKWebView (OGG absent) ; prévoir un repli (H264 → VP8, sons OGG → autre format) si nécessaire.
6. **`window.open`** (cf. `M1-ORIGIN-FIXES.md`) : plugin `opener` à envisager pour les liens externes ; hors périmètre média mais même capability.

## 6. Limites
- Aucun test en WebView réelle : toutes les mentions *(à vérifier)* sont des hypothèses à valider (Windows en premier, puis Linux).
- Les tests simulent `getUserMedia`/`getDisplayMedia` ; ils prouvent le **repli logique** du frontend, pas la capture effective.
- `shareAudio` par défaut à `false` sous Tauri (§0) : décision non prise, sans modification du store upstream.
