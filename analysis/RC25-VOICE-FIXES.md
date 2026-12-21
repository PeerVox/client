# RC25 — Bugs vocaux RC24 : TURN (serveur) et micro (frontend)

Date : 21/12/2026. Cible : client Tauri sous Arch Linux (WebKitGTK 2.54.5, GStreamer Arch).
Périmètre : `frontend/` (correctif micro, livré) + instructions serveur TURN (à appliquer par l'exploitant).
`src-tauri/`, `tauri.conf.json` et l'infrastructure LiveKit/HAProxy/Traefik non modifiés par l'agent.

## Bug 1 — Connexion LiveKit : `Invalid TURN URL query string`

**Symptôme (RC24)** : la connexion vocale échoue avec `SyntaxError: Invalid TURN URL query string`.

**Cause (lue dans le source WebKit webkitgtk 2.54.5)** :
- Le frontend ne fournit aucun `rtcConfig.iceServers` (`new Room(...)` de `useLiveKit.ts:912` sans iceServers), donc `makeRTCConfiguration` (livekit-client ~23699-23732) applique les `iceServers` du serveur tels quels (`if (serverResponse.iceServers && !rtcConfig.iceServers)`).
- WebKit rejette l'URL TURN du serveur :
  - `RTCPeerConnection.cpp:559` : si le query de l'URL TURN contient un `?transport=` **imbriqué** (un second `?`), → `SyntaxError "Invalid TURN URL query string"`, levé à la création du `RTCPeerConnection` (avant tout gathering ICE).
  - `wk_GStreamerIceAgent.cpp:216-240` `validateTurnServerURL` : scheme `turn:`/`turns:` uniquement ; query = **seul** paramètre `transport` ∈ {`udp`,`tcp`} ; `user()` et `password()` obligatoires ; port défaut 3478 (turn) / 5349 (turns).
  - `wk_GStreamerMediaEndpoint.cpp:450-451` : WebKit **injecte** `username`/`credential` (champs séparés de l'`RTCIceServer`) dans l'URL avant `add-turn-server`. Le serveur doit fournir `username` ET `credential` pour les TURN (sinon `InvalidAccessError "TURN/TURNS server requires both username and credential"`).

**Conclusion** : l'URL TURN émise par le serveur LiveKit est malformée (query avec un second `?`, ou paramètres extras). Le frontend ne peut pas réparer une URL malformée (il ne contrôle pas la config TURN du serveur), et « STUN-only » (= désactiver TURN) est interdit. **Correctif = serveur uniquement.**

### Instructions serveur (à appliquer côté LiveKit / coturn)

1. Émettre une URL TURN propre — **un seul `?`**, uniquement le paramètre `transport` :
   - `turn:<host>:3478?transport=tcp` ou `turn:<host>:3478?transport=udp`
   - `turns:<host>:5349?transport=tcp`
2. Fournir `username` et `credential` **séparément** (champs de l'`iceServer`), pas incrustés dans l'URL — WebKit les injecte (`wk_GStreamerMediaEndpoint.cpp:450-451`).
3. Aucun second `?`, aucun autre paramètre de query (ni `?transport=tcp&foo=bar`, ni `?transport=tcp?transport=udp`).
4. Vérification : inspecter les `iceServers` de la réponse LiveKit (endpoint token) et confirmer que chaque URL TURN a un seul `?` avec uniquement `transport=`.

## Bug 2 — Capture micro : `Audio capture was requested but no device was found amongst 3 devices`

**Symptôme (RC24)** : l'acquisition du micro échoue ; WebKit énumère 3 devices mais n'en trouve aucun conforme.

**Analyse (lue dans le source WebKit + livekit-client)** :
- `getUserMediaDevices` (`RealtimeMediaSourceCenter.cpp` / RMSC 242-273) appelle `createAudioCaptureSource(device, …)` avec contraintes **vides**, puis `hasAnyInvalidConstraint(request.audioConstraints)`. Si la contrainte `deviceId: { exact: deviceId }` ne matche aucun device énuméré, **tous** les devices sont sautés → `audioDeviceInfo` vide → message l. 341.
- `gstreamerDeviceWithUID` (`GStreamerCaptureDeviceManager.cpp:169-183`) matche `persistentId()` dans `m_gstreamerDevices` (résultat de `captureDevices()`), donc les devices énumérés se retrouvent par construction ⇒ l'échec vient de la contrainte `deviceId: { exact }` sur un device sélectionné **absent de l'énumération**.
- Contraintes envoyées par `AudioManager.ts:321-330` : `deviceId` (`exact` sauf `'default'`), `echoCancellation`, `noiseSuppression`, `autoGainControl` + variantes `goog*`.
- Mapping `deny()` (`wk_UserMediaRequest.cpp:237-285`) : `NoCaptureDevices`→NotFoundError, `InvalidConstraint`→OverconstrainedError, `HardwareError`→NotReadableError, `PermissionDenied`→NotAllowedError. Fallback frontend = « tout sauf NotAllowedError ».

**Correctif frontend (livré, commit `73fd8533`)** — `frontend/src/hooks/useLiveKit.ts` (catch `syncMic` ~648-679) :
- `NotAllowedError` inchangé (permission refusée → pas de fallback).
- Sinon : `fallbackDevice = inputDeviceId !== 'default' ? 'default' : null` → `setInputDevice('default')` + toast `'Microphone unavailable — switched to the system default.'` (`'warning'`).
- Si déjà sur `'default'` : toast `'Microphone not available.'` + `console.warn` (sans identifiants de device).
- Plus de `throw err` : l'échec d'acquisition ne bloque plus la connexion.
- Test : `frontend/src/hooks/useLiveKit.micFallback.test.ts` (3 cas).

**Pourquoi le fallback suffit** : les 3 devices énumérés sur Arch viennent du provider **pulseaudio** (pipewire-pulse fournit un serveur Pulse ; `libgstpulseaudio.so` embarqué, `libgstalsa` absent). Le micro est accessible via pulseaudio, donc `'default'` résout vers un device pulseaudio usable.

## Décision : embarquement pipewire natif → reporté à RC26

- `libgstpipewire.so` **n'est pas** dans `gst-plugins-good` d'Arch (liste fichiers 1.28.10-2 vérifiée : seuls `libgstpulseaudio.so`, `libgstjack.so`, etc. ; pas de pipewire, pas de alsa).
- `PipeWireCaptureDeviceManager` = caméra uniquement (« We don't support audio capture yet »).
- Le fallback frontend RC25 règle le symptôme du micro ; l'embarquement pipewire natif est une **amélioration** (accès direct aux devices pipewire), non requise pour que le micro fonctionne.
- Non vérifiable localement (pas de `libgstpipewire.so` sur l'hôte Debian, build Tauri Linux impossible) → risque de régression CI. **Décision : reporter à RC26** (éventuellement avec copie conditionnelle + gate souple).

## Validation RC25

- Commit `73fd8533` sur `feat/v1.0.0`, tag `v1.0.0-rc.25` poussé.
- Run Gitea 2876 : **completed / success** (4 jobs : Linux quality gates + DEB/RPM/AppImage, Linux native Arch, Windows EXE, Windows NSIS).
- Quality gates : frontend **371 fichiers / 3759 tests PASS** (+1 todo), `useLiveKit.micFallback.test.ts` (3 tests) passant ; Rust test + Clippy + Cargo audit + lockfile/format OK.
- Job Arch : webrtcbin embarqué + hook AppRun GStreamer (scanner path) vérifiés (correctif RC24 preserve).
- Release `v1.0.0-rc.25` prerelease publiée : 14 assets (AppImage linux-arch 191 Mo, AppImage linux-x64 118 Mo, .deb, .rpm, win-x64.exe 19 Mo, win-x64-setup.exe 6,7 Mo + STATUS/architecture).

## Limite / test matériel

Le correctif micro et le webrtcbin ne sont pas testés en WebView réelle (Arch) : le test concret (connexion vocale + micro) requiert l'utilisateur sur sa machine Arch. Le Bug 1 (TURN) requiert l'exploitation de la correction serveur côté exploitant.