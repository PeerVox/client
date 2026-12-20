# V1 — Déconnexion immédiate à l'entrée d'un salon vocal (instance de test)

Date : 19/12/2026. Symptôme (utilisateur) : serveur, salon textuel et messagerie OK ; **entrer dans un salon vocal = déconnexion immédiate**.
Périmètre : `frontend/` (client). `src-tauri/` et serveur non modifiés.

## 0. Résumé honnête

- **Mise à jour 20/12/2026 — blocages levés, cause racine toujours NON établie pour le client Tauri.** Les identifiants de `test.env` fonctionnent désormais (login `alice` → 200 + jeton). `POST /api/livekit/token {channelId: 392620073421090820}` → 200, `url = wss://backspace-test.thelasky.fr/livekit` (non vide). **Test navigateur réel** (Chrome headless + `livekit-client` 2.26.3, même jeton) : `EVENT connected`, `state=connected`, stable 6 s, déconnexion propre → **la signalisation serveur/LiveKit fonctionne aujourd'hui**. H1 (CSP `ws:`) et H2 (`url` vide/503) sont **écartées** pour cette instance. Le symptôme « déconnexion immédiate » signalé par l'utilisateur sur la RC ne se reproduit pas via un client web standard : suspects restants = spécifique WebView2/Tauri, ou configuration serveur antérieure déjà corrigée, ou H4 (identité dupliquée).
- **Cause racine : NON établie avec preuve** pour l'échec observé sur la RC ; le diagnostic visible (toast, §3) reste la marche à suivre.
- **Défaut client prouvé (corrigé)** : tout échec d'entrée vocale était **muet et invisible** : aucun log, et `leaveVoice()` vide `currentVoiceChannelId`, ce qui fait disparaître `VoiceControls` (`VoiceControls.tsx:46` renvoie `null`), donc le message `connect_failed` n'est jamais affiché. L'utilisateur voit « déconnexion immédiate » sans raison. Corrigé (§3) pour que la prochaine tentative **dise pourquoi**.
- **Hypothèse n°1 la plus plausible (non prouvée)** : CSP Tauri trop stricte pour la signalisation LiveKit en `ws://` (§2-H1).
- **Portée : vocal seul, session intacte** (prouvé par lecture + test, §4).

## 1. Flux d'entrée vocale (client = upstream, aucune divergence de protocole)

1. Clic → `joinVoiceChannel` (`utils/voice.ts:197`) : `setCurrentVoiceChannel`, pré-armement micro (`preArmMicrophone`), puis `connectFn(channelId)`.
2. `useLiveKit.connect` (`hooks/useLiveKit.ts`) : `AudioManager.resumeContext()` (n'échoue pas : erreurs capturées, `AudioManager.ts:157-167`) → **REST** `POST /api/livekit/token` `{channelId}` (ou `{dmChannelId}` ; DM fédéré : jeton fourni par la sonnerie) → `new Room(...)` → `room.connect(url, token)` (signalisation WebSocket LiveKit, puis WebRTC/ICE) → `registerWithServer()` = **WS** `voice_join {channelId}` + statut.
3. Événements WS attendus ensuite : `voice_state_update`, `space_voice_state` (`useWebSocket.ts:758,774`).
4. Serveur upstream (`/home/ai/projects/backspace-upstream/packages/server/src/routes/livekit.ts`) : `503 voice_disabled` si `LIVEKIT_API_KEY/SECRET` absents ; `404 channel_not_found` ; `403 voice_connect_forbidden` (permission CONNECT) ; sinon `200 {token (TTL 1 h), url: config.livekit.url ?? ''}` — **`url` vaut `''` si `LIVEKIT_URL` n'est pas défini** (`livekit.ts` fin de route) → `room.connect('', …)` échoue côté client.
5. Comparaison avec le fork KriKrixs (1.13.0, `/tmp/krikrixs/repo`) : sur `useLiveKit.ts` seulement des changements de **grille de tuiles** (`representsParticipant`, `findFocusedTile`) ; `routes/livekit.ts` inchangé ; `ws/handler.ts` : 22 lignes (non liées au vocal d'après `git diff --stat`, non relues en détail). **Notre portage vocal = upstream à l'identique** hors `defaultShareAudio()` (`platform.ts`, valeur par défaut « partager l'audio »), vérifié par `diff` des trois fichiers `useLiveKit.ts`, `voiceStore.ts`, `utils/voice.ts`.
6. Réécriture d'URL Tauri (`platform/instanceRouting.ts`) : ne touche que `/api|/uploads|/ws` de la même origine que la page ; l'URL LiveKit (autre hôte) passe inchangée. Pas d'impact attendu.

## 2. Hypothèses classées par preuve

| # | Hypothèse | Preuve | Statut |
|---|---|---|---|
| **H0** | Échec muet : n'importe quelle cause ci-dessous ferme le vocal sans message ni log | `catch` sans log dans `useLiveKit.ts` (avant correctif), `VoiceControls.tsx:46` | **Prouvé** (lecture + test), corrigé |
| **H1** | **CSP Tauri bloque `ws://` / `http://` (LiveKit non TLS)** : `tauri.conf.json` `connect-src 'self' ipc: http://ipc.localhost https: wss: blob: data:` — pas de `ws:` ni `http:`. Le serveur upstream, lui, émet `connect-src 'self' https: http: wss: ws: blob: data:` + l'origine LiveKit (`utils/csp.ts:65-74`) : en navigateur / Electron un LiveKit en `ws://` fonctionne, en Tauri non. L'instance de test envoie bien `https: http: wss: ws:` (en-tête relevé). | CSP : **prouvé** (lecture des deux). Que l'URL LiveKit de l'instance soit en `ws://` : **inconnu** | Hypothèse n°1 |
| H2 | `LIVEKIT_URL` / clés non configurés sur l'instance de test (`url:''` ou 503 `voice_disabled`) → échec immédiat. Texte/messagerie fonctionnent sans LiveKit, ce qui colle avec le symptôme. | Code serveur (lecture). Config de l'instance : **inconnue** | À vérifier côté serveur |
| H3 | Permission `CONNECT` refusée (`403 voice_connect_forbidden`) pour l'utilisateur du test | Code serveur | À vérifier (le toast le dira désormais) |
| H4 | `DUPLICATE_IDENTITY` : même compte connecté en parallèle (navigateur + client Tauri) → LiveKit expulse (`useLiveKit.ts`, raisons terminales → `handleForceDisconnect`) | Code client | Possible, non prouvé |
| H5 | Réseau : UDP/TURN bloqué → après `connect`, `Disconnected` avec raison réseau → `network_disconnect` (ici le vocal reste « actif » avec bouton de reprise, ≠ sortie immédiate) | Code client | Peu probable pour une sortie *immédiate* |
| H6 | Permissions micro WebView2 | `NotAllowedError` à l'armement ou à `syncMic` → **mode auditeur, pas de déconnexion** (`voice.ts:150`, `useLiveKit.ts:540-575`) | **Écarté comme cause** de la sortie |

## 3. Correctif appliqué (client)

`frontend/src/hooks/useLiveKit.ts` :
- suivi de l'étape (`failedStage` : `token` puis `connect`) ;
- `console.error('[LiveKit] Voice join failed at stage "…"', err)` — pas de jeton ni d'URL journalisés ;
- **toast** après `leaveVoice()` : « Connection Failed — <cause> », cause = message localisé du code serveur (`describeError`, ex. `voice_disabled`, `voice_connect_forbidden`) à l'étape jeton, message du SDK à l'étape connexion.
Aucun changement de logique de reconnexion, aucune protection de sécurité modifiée.

Tests (`useLiveKit.localRow.test.ts`, +2) : (a) jeton refusé `503 voice_disabled` → `currentVoiceChannelId=null`, `authStore.user` et `token` **inchangés**, `room.connect` jamais appelé, log « stage "token" », toast ; (b) `room.connect` rejeté → log « stage "connect" », toast avec le message. `tauriCsp.test.ts` : `it.todo` documentant le besoin `ws:`.

## 4. Vocal seul ou session entière ?

**Vocal seul** (lecture + test) : chemin d'erreur = `useLiveKit.connect` catch → `voiceStore.leaveVoice()` (état vocal uniquement). `onUnauthorized` (déconnexion de session) n'est déclenché que sur un `401` d'une route authentifiée (`api/client.ts:492`) ; un `401` sur `/livekit/token` serait le seul cas où la session est invalidée (jeton de session expiré — pas le symptôme décrit, la messagerie fonctionnant). Les erreurs `503/403/404` n'affectent pas la session. Les raisons terminales LiveKit appellent `handleForceDisconnect` (vocal uniquement).

## 5. Ce qui est testable localement / ce qui ne l'est pas

Vitest (jsdom, LiveKit/WebRTC simulés) couvre : stores vocaux, entrée/sortie, erreurs de jeton/connexion, DM, caméra, partage, PTT, périphériques (suites existantes, voir résultat de la suite complète). **Aucun test ne valide** : audio bidirectionnel réel, ICE/STUN/TURN, WebView2 (micro/caméra/`getDisplayMedia`), appels privés bout en bout, push-to-talk global (`syncKeybinds → false` sous Tauri : **pas de PTT global**, connu), partage d'écran réel.

## 6. À faire (test réel sur l'instance) — ordre recommandé

1. Relancer l'entrée vocale avec ce correctif (RC suivante) : le toast + la console (WebView2 devtools) donnent l'étape et la cause → **tranche H1/H2/H3** sans autre hypothèse.
2. Côté serveur de test (humain) : vérifier `LIVEKIT_URL`, `LIVEKIT_API_KEY`, `LIVEKIT_API_SECRET` ; ou `curl -X POST …/api/livekit/token` avec un jeton de session valide (statut + `url` non vide).
3. **Si `url` commence par `ws://` ou `http://` → Codex : ajouter `ws:` (et `http:` si nécessaire) à `connect-src` dans `src-tauri/tauri.conf.json`** (parité avec la CSP serveur). Ne pas l'appliquer sans cette preuve : élargir la CSP est une décision sécurité humaine ; `wss://` est déjà autorisé.
4. Comptes de test : `test.env` est obsolète (401) → à régénérer par l'utilisateur.
5. Tester `DUPLICATE_IDENTITY` (H4) : fermer toute autre session du même compte.

Vérifiez les références de code avant de vous y appuyer.
