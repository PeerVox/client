# Authentification, uploads & fédération Backspace

Source : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Fondations : `packages/server/src/utils/auth.ts`, `routes/auth.ts`, `routes/files.ts` (tus), `routes/federation/handlers/*` (s2sAuth, peerHandshake, relay, approvals, attach, lookup, syncPage).

## 1. Authentification JWT

- **Algorithme : HS256**, secret serveur. Header `Authorization: Bearer <token>`.
- **Payload** : `{ userId, username, iat }`, `expiresIn` configurable.
- **Révocation** : `verifyJwtAndUser` recharge l'utilisateur et rejette si `isDeleted`, ou si `iat < passwordChangedAt/1000` (changement de mot de passe invalide les JWT antérieurs).
- **Mots de passe** : **bcrypt** (`config.passwordHashCost`). `hashPassword` / `verifyPassword`.
- **Hooks** : `authenticate` (preHandler par route ou plugin-level), `requireAdmin`, `requireLocalUser`.
- **Statut en ligne** : `status='online'` est fixé **exclusivement** par le chemin d'auth WebSocket (`ws/handler.ts`), pas par le login REST (évite les lignes « stuck online »).

## 2. Endpoints d'authentification (`routes/auth.ts`)

### POST /api/auth/register (public, rate-limit 10/2min/IP)
Champs : `username`, `password`, `displayName?`, `avatarColor?`, `homeInstance?`, `homeUserId?`, `inviteToken?`.
- **Chemin local** : username strict `[a-z0-9_]` 3-32 ; gate `registrationOpen` (instance_settings, sinon env) ; si fermé, `inviteToken` requis ( redemption atomique en transaction SQLite) ; sinon token ignoré.
- **Chemin fédération** (`homeInstance` fourni) : username **doit** être `username@domain` ; gate `federatedRegistrationOpen` (NOT NULL DEFAULT 1) ; `inviteToken` ignoré ; **ne bind jamais** à une ligne existante (stub relay `passwordHash='!federation-replicated'`).
- **Premier utilisateur** (local, userCount==0) → **admin de l'instance**.
- Réponse **201** : `{ token, user }` (sanitizeUser).

### GET /api/auth/check-username (public, 30/min/IP)
Réponse `{ available, reason?, code?, details? }` — ne suit PAS le contrat d'erreur (compat clients anciens) ; code/details pour localisation.

### GET /api/auth/check-invite (public, 30/min/IP)
Réponse **toujours 200**, body discriminate : `{ valid, reason?, name? }`. **Bouclier d'énumération collapsed** : revoked/not-found/malformed → `invalid` ; seuls `expired`/`exhausted` surfacent ; `name` seulement si valide.

### POST /api/auth/login (public, 15/2min/IP)
Champs : `username`, `password`. bcrypt verify.
- **Fédéré, mot de passe invalide localement** : tentative de **self-heal** via l'instance home (`POST https://<homeInstance>/api/auth/login`, timeout 10 s) — **gate epoch** : `fetchPeerEpoch` (HMAC signé) doit matcher le baseline `peerInstanceId` ; `isSameHomeAccount` vérifie que c'est bien l'identité home de la ligne. Sinon `invalid_credentials`. Re-hash local **sans** toucher `passwordChangedAt`.
- **Compte détaché** (`federationHomeOrphaned=1`) : self-heal désactivé, login hash local uniquement.
- Réponse **200** : `{ token, user }`.

### POST /api/auth/attach-proof (auth, 5/15min) — fédération
Mint un **proof token** one-shot pour ré-attach de compte détaché sur un pair. **Comptes natifs uniquement** (`native_account_required` sinon). TTL **60 s**, single-use, lié à `targetDomain`.

## 3. Uploads de fichiers (`routes/files.ts`, tus)

- **Protocole : tus** (resumable uploads) via `@tus/server` + `@tus/file-store`.
- Staging : `config.tusUploadDir` (`<UPLOAD_DIR>/.tus`), `expirationPeriodInMilliseconds` (nettoyage des uploads abandonnés).
- **Auth inline** dans `onIncomingRequest` : Bearer requis (401 sinon) ; **ownership guard** pour GET/PATCH/DELETE ciblant un uploadId (pas d'accès aux uploads d'autrui).
- **Rate limit** : 30 création d'uploads / min / user.
- **Service des fichiers terminés** : `GET /api/uploads/:filename` (fichier complet, hors `.tus`).
- **Nettoyage admin** : `POST /api/admin/storage/cleanup-tus` (`maxAgeHours?`, `dryRun?`) — sweep filesystem-only des uploads `.tus` périmés.
- **Client web** : `tus-js-client` (résout `Location` relatif contre l'origin d'upload).

**Implication Rust** : le client doit implémenter le client tus (ou l'équivalent) pour les uploads reprenables ; `tus` n'a pas de SDK Rust officiel → à porter (ou utiliser `reqwest` + protocole tus manuel).

## 4. Fédération (S2S)

### Auth S2S HMAC (`s2sAuth.ts` — `authenticateS2SPeer`)
Préambule partagé par 6 endpoints HMAC-signés, **dans cet ordre** :
1. **Parser les en-têtes fédération** (origin, signature, timestamp, nonce) — manquants/malformés → **401**.
2. **Résoudre le pair** par origin ; exiger `status === 'active'` — sinon **403**.
3. **Rate-limit** sur `peer.origin` **avant** la vérif HMAC (pas de coût HMAC sur un flood) — **429** (+ `Retry-After`).
4. **Vérifier la signature HMAC** sur le body sérialisé exact (`verifyPeerSignature`, honore la rotation grace) — **401**.
5. **Protection replay par nonce** : présent+dupliqué → **409** ; absent alors que le pair a annoncé nonce support → **401** ; absent sinon → passe (warn optionnel).

**Non-adopters (auth bespoke, ne pas fusionner)** :
- `POST /api/federation/epoch` : gate `status !== 'revoked'` (pair needs_attention/unreachable peut piloter RECOVERY), **400** sur en-têtes manquants, **pas** de nonce.
- `POST /api/federation/peer/rotate` : active-only, **pas** de nonce (le body de rotation est l'unité replay).
- `POST /api/federation/peer/denied` : gate `awaiting_approval` (404 no row, 409 wrong status), secret synthétique no-grace.
- **Premier contact** (`/peer/accept`, `/peer/initiate`, `/peer/ensure`) : **JWT, pas S2S-HMAC**.

### Statuts de pair (`federation_peers.status`)
`active`, `pending`, `awaiting_approval`, `rejected`, `revoked`, `needs_attention`, `unreachable`, `accepted`.

### Handlers fédération (`routes/federation/handlers/`, 3381 lignes)
| handler | lignes | rôle |
|---|---|---|
| `peerHandshake.ts` | 503 | handshake S2S initial (establishment) |
| `syncPage.ts` | 520 | synchronisation paginée entre pairs |
| `approvals.ts` | 688 | approbations de peering |
| `peerAdmin.ts` | 420 | administration des pairs |
| `relay.ts` | 344 | relay d'événements/messages S2S |
| `attach.ts` | 318 | ré-attach de comptes détachés (attach-proof) |
| `lookup.ts` | 151 | lookup d'identités |
| `s2sAuth.ts` | 138 | auth HMAC partagée |
| `signedResponse.ts` | 24 | signature des réponses |

### Identité fédération (`federation/identity.ts`)
`findFederatedUser`, `resolveLocalUser`, `resolveOrCreateReplicatedUser`, `relayActorOfUser`, `getOurIdentityDomain`, `isOwnDomain`, `extractDomain`, `sameRelayActor`. Les utilisateurs fédérés sont des **stubs** (`passwordHash='!federation-replicated'`) avec `homeInstance`/`homeUserId` ; DM fédérés portent `federatedId` ; `read_state_update` relayé peer-à-peer.

### Epoch guard
Le **baseline epoch** (`peerInstanceId`) protège contre les instances reset (nouvelle incarnation sur le même domaine). `fetchPeerEpoch` (HMAC signé les deux sens) ; `currentEpoch !== peerInstanceId` → fail closed. Évite le MITM TLS et le hijack d'incarnation.

## 5. Implications pour le client Rust

1. **JWT** : stocker le token (keyring), gérer l'expiry + révocation (401 → re-login), bcrypt côté serveur (le client ne hashe pas).
2. **Register/login** : gates local/fédéré, invite tokens, format `username@domain` pour fédération.
3. **Uploads tus** : porter un client tus (resumable) — pas de SDK Rust officiel, à implémenter sur `reqwest`.
4. **Fédération** : le client est **origin-aware** (multi-instances) ; S2S HMAC est côté serveur (le client ne signe pas les S2S), mais il consomme les événements fédération WS et routage DM par instance.
5. **Epoch guard / attach-proof** : gérés serveur ; le client participe au ré-attach via attach-proof (natif uniquement).
6. **Statut en ligne** : piloté par le WS auth, pas le login.

**AMBIGU** : le détail exact du handshake S2S initial (payloads `peer/initiate`/`accept`/`ensure`) et la machine à états du peering sont dans `docs/systems/federation.md` + `peerHandshake.ts` (non intégralement repris) ; la rotation de secret HMAC (grace) est dans `utils/federationAuth.ts`.

VERDICT: COMPLETE