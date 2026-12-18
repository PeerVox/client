# M1 — Correctifs médias et flux (frontend, cible Windows / WebView2)

Suite de `M1-MEDIA-AUDIT.md`. Tout est dans `frontend/` ; `tauri.conf.json` et `src-tauri/` non touchés. **Aucun test en WebView réelle** : ce qui suit est validé par tests jsdom avec réseau et API média simulés.

## 1. Smoke test des flux principaux
`frontend/src/platform/smoke.flows.test.ts` (3 tests) fait tourner les **vrais stores upstream** (`authStore`, `spaceStore`, `chatStore`, client `api`) avec le bridge Tauri simulé (`invoke`) et un faux serveur derrière `fetch`, routage d'instance actif :
- login → jeton mémorisé, utilisateur chargé, requête vers `https://<instance>/api/auth/login` ;
- `loadSpaces` → `loadSpaceDetail` (salons) → `loadMessages` → `sendMessage` : le POST part vers l'instance avec `Authorization: Bearer <jeton>` et le message apparaît dans le store ;
- DM : liste, création, envoi ; toutes les requêtes ciblent l'instance.

**Résultat : aucun bug du portage n'a été mis au jour par ce parcours** (hors mocks à compléter côté test : `disconnectAllRemote` du module WebSocket). Limite : le serveur est simulé et le WebSocket est mocké ; la temps réel, le rendu React et les vrais formats de réponse du serveur ne sont pas exercés.

Un manque trouvé et corrigé dans le portage : **les notifications** (voir §2.4).

## 2. Correctifs appliqués
1. **Défaut « partager l'audio »** (`platform.ts: defaultShareAudio()`, utilisé par `voiceStore.ts` pour la valeur initiale et la migration v11). Sous Tauri/Windows : `true` (WebView2/Chromium propose l'audio système dans `getDisplayMedia`). Tauri/Linux et macOS : `false`. Electron : `false` (inchangé). Navigateur : `true` (inchangé). Hypothèse WebView2 *non vérifiée* (voir §3).
2. **Sons d'interface** (`AudioManager.ts`) : un son dont le chargement/décodage échoue est mémorisé dans `failedSounds` ; plus de `fetch` ni de `console.error` à chaque lecture. Pertinent pour les WebView qui ne décodent pas l'OGG (voir §3). Aucun impact sur WebView2 (OGG décodé).
3. **Réécriture de `src`** (propriété) : déjà livrée (`instanceRouting.ts`, rapport précédent).
4. **Notifications** (`tauriBridge.ts`) : `showNotification` appelle la commande Rust `send_notification` (capability `notification-commands`, présente dans `default.json`) ; si elle échoue, repli sur `new Notification()` quand la permission est accordée. Avant : aucune notification (no-op).
5. **Permissions micro/caméra** : aucun code à ajouter côté frontend. Le frontend gère déjà `NotAllowedError`, les libellés vides, l'absence de `permissions.query`, et affiche les consignes de déblocage Windows (`getHardBlockedPlatform` → `'windows'`, car `platform` du bridge vient du user-agent). Le comportement d'invite de WebView2 est du ressort du shell Rust (§3).

## 3. Besoins CSP et Rust (à appliquer par Codex ; non modifiés ici)
**CSP (`tauri.conf.json`)**, propositions inchangées par rapport à l'audit :
- `frame-src https:` : sans lui, `default-src 'self'` bloque les iframes d'embed (YouTube, etc.).
- `connect-src` + `blob: data:` : `fetch()` d'URL blob/data (copie/téléchargement d'image). *À vérifier en WebView2.*
- Sans changement : `media-src 'self' https: blob: data:`, `worker-src blob:`, `wasm-unsafe-eval`, `wss:` suffisent aux chemins média Windows.

**Windows / WebView2 à valider sur machine :** invite de permission micro/caméra (comportement par défaut de wry/WebView2 : *non vérifié*), sélecteur `getDisplayMedia` et case audio, H264 (codec par défaut de la publication vidéo ; WebView2 le gère), `AudioWorklet`/RNNoise sous CSP.

## 4. Reste spécifique aux autres plateformes (non traité)
| Plateforme | Point | État |
|---|---|---|
| Linux (WebKitGTK) | `enable-media-stream` + gestionnaire `permission-request` (Rust) ; `getDisplayMedia` selon version / PipeWire / portail ; H264 via GStreamer ; défaut `shareAudio=false` | Rust + validation machine |
| macOS (WKWebView) | `Info.plist` (micro, caméra), entitlements, autorisation d'enregistrement d'écran ; OGG non décodé → sons d'interface muets (échec mémorisé, silencieux) ; `getDisplayMedia` limité | Rust + assets (prévoir un autre format) |
| iOS / Android | Descriptions d'usage / permissions manifeste, `onPermissionRequest` ; `getDisplayMedia` absent ou limité ; autoplay | Rust + produit |
| Toutes | Raccourcis globaux PTT (`syncKeybinds` → `false`) ; audio système exclu de l'application ; grille de vignettes de sources | Aucun équivalent Tauri (audit M0) |

## 5. Tests ajoutés
- `smoke.flows.test.ts` (3), `mediaFixes.test.ts` (4 : défaut `shareAudio` ×3, cache d'échec des sons), `tauriBridge.test.ts` (+2 : `send_notification`, repli `Notification`).
- Suite complète : 333 fichiers, 3386 tests passés, 2 `todo` (CSP) ; `tsc` et `pnpm build` OK.

## 6. Limites
- Aucune exécution dans WebView2 : « fonctionnel de bout en bout sur Windows » n'est **pas démontré** ; ce qui est démontré est la cohérence logique du frontend avec le bridge et un serveur simulé.
- Le temps réel (WebSocket, présence, voix LiveKit) n'est pas couvert par le smoke test.
- `defaultShareAudio` repose sur le comportement attendu de WebView2 : à confirmer, sinon revenir à `false`.
