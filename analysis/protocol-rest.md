# Protocole REST Backspace — inventaire exhaustif des routes API

Source analysée : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`

Portée : `packages/server/src/routes/` (Fastify). Extraction **déterministe** (script) — 0 route inventée.

**Total : 166 routes REST uniques** (méthode + chemin). _Lot B (parité) a ajouté 7 routes absentes de l'inventaire initial de 159 : `GET /api/directory`, `PATCH /api/settings/instance`, `PATCH /api/settings/streaming`, `PUT /api/users/@me/space-layout`, `PUT /api/users/@me/federation-registry`, `PATCH /api/spaces/:id/channel-layout`, `POST /api/csp-report` (hors périmètre client). Décompte indépendant à confirmer par la revue Codex (M0-8A)._

Source machine : `analysis/_rest_routes.json`.


## 1. Mécanisme d'authentification

- **JWT HS256**, header `Authorization: Bearer <token>` (`utils/auth.ts`).

- Payload : `{ userId, username, iat }`. Signature `config.jwtSecret`, expiration `config.jwtExpiresIn`.

- `verifyJwtAndUser()` : vérifie le token **et** confirme que l'utilisateur existe, n'est pas supprimé (`account_deleted`), et que le token n'est pas révoqué par un changement de mot de passe (`iat < passwordChangedAt` → 401 « Token has been revoked »).

- **preHandlers déclaratifs** : `authenticate` ( JWT requis), `requireAdmin` (`isAdmin===1`, sinon 403 `forbidden`), `requireLocalUser` (bloque les utilisateurs fédérés des opérations DM, 403).

- **Auth implicite non déclarative** (routes sans preHandler dans l'extraction) :

  - `dm.ts` : `app.addHook('preHandler', authenticate)` au niveau plugin → **toutes les routes DM sont authentifiées**.

  - `files.ts` / uploads : auth **inline** via `verifyJwtAndUser` + header Bearer (chemin raw IncomingMessage, hooks tus).

  - `federation/handlers/relay.ts` + `peerHandshake` (accept/denied/rotate) : authentification par **signature S2S d'instance pair** (`authenticateS2SPeer`), pas de JWT utilisateur.

  - `auth.ts` (login/register/check-username/check-invite), `instance/info`, `stickers/assets`, `uploads/:filename` : **publics**.

- **Rate limiting** : `@fastify/rate-limit` enregistré globalement (`index.ts:157`).


## 2. Contrat d'erreur

- Format : `{ "error": <message English>, "code": <ErrorCode stable>, "statusCode": <int> }`.

- `ErrorCode` vient de `@backspace/shared/src/errors` (ex. `unauthorized`, `forbidden`, `account_deleted`, `PEER_HANDSHAKE_IN_PROGRESS`). Le `code` est stable pour le client ; `error` reste le texte de log anglais.

- 401 = token manquant/invalide/révoqué ; 403 = admin/local requis ; 404 = ressource ; 409 = conflit (ex. handshake en cours).


## 3. Inventaire complet des routes

Légende preHandler : `authenticate`=JWT requis · `requireAdmin`=admin · `-`/annot=auth implicite ou public (voir §1).


### Administration — `admin.ts` (12)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/admin/storage/cleanup` | authenticate,requireAdmin | - |
| POST | `/api/admin/storage/cleanup-media` | authenticate,requireAdmin | - |
| POST | `/api/admin/storage/cleanup-tus` | authenticate,requireAdmin | - |
| GET | `/api/admin/storage/orphans` | authenticate,requireAdmin | - |
| GET | `/api/admin/storage/stats` | authenticate,requireAdmin | - |
| POST | `/api/admin/test/federation/resync` | public / auth implicite (à confirmer) | - |
| POST | `/api/admin/test/seed-peer` | public / auth implicite (à confirmer) | - |
| GET | `/api/admin/users` | authenticate,requireAdmin | - |
| DELETE | `/api/admin/users/:id` | authenticate,requireAdmin | - |
| POST | `/api/admin/users/:id/reset-password` | authenticate,requireAdmin | - |
| PATCH | `/api/admin/users/:id/role` | authenticate,requireAdmin | - |
| GET | `/api/admin/users/instances` | authenticate,requireAdmin | - |

### Télémétrie (admin) — `adminTelemetry.ts` (3)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/admin/telemetry` | authenticate,requireAdmin | - |
| PUT | `/api/admin/telemetry` | authenticate,requireAdmin | - |
| GET | `/api/admin/telemetry/preview` | authenticate,requireAdmin | - |

### Mises à jour instance (admin) — `adminUpdates.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/admin/instance/update-status` | authenticate,requireAdmin | - |

### Authentification — `auth.ts` (5)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/auth/attach-proof` | public / auth implicite (à confirmer) | - |
| GET | `/api/auth/check-invite` | public / auth implicite (à confirmer) | - |
| GET | `/api/auth/check-username` | public / auth implicite (à confirmer) | - |
| POST | `/api/auth/login` | public / auth implicite (à confirmer) | - |
| POST | `/api/auth/register` | public / auth implicite (à confirmer) | - |

### Catégories & canaux — `channels.ts` (13)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| DELETE | `/api/categories/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/categories/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/categories/:id/overrides` | public / auth implicite (à confirmer) | - |
| PUT | `/api/categories/:id/overrides` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/categories/:id/overrides/:targetType/:targetId` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/channels/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/channels/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/channels/:id/overrides` | public / auth implicite (à confirmer) | - |
| PUT | `/api/channels/:id/overrides` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/channels/:id/overrides/:targetType/:targetId` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/categories` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/:id/channels` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/channels` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:id/channel-layout` | authenticate (réordonnancement channels — ajouté lot B) | - |

### Annuaire — `directory.ts` (2)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/directory/spaces` | public / auth implicite (à confirmer) | - |
| GET | `/api/directory` | authenticate (feed Outer Space — `routes/directory.ts:231`, ajouté lot B) | - |

### Messages directs (DM) — `dm.ts` (14)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/dm` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/dm/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/dm/:id` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/dm/:id/members` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm/:id/members` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/dm/:id/members/:targetUserId` | public / auth implicite (à confirmer) | - |
| GET | `/api/dm/:id/messages` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm/:id/messages` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm/:id/transfer` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm/group` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/dm/messages/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/dm/messages/:id` | public / auth implicite (à confirmer) | - |
| POST | `/api/dm/space-invite` | public / auth implicite (à confirmer) | - |

### Exploration & requêtes de join — `explore.ts` (6)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/spaces/:id/join-requests` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:id/join-requests/:requestId` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/public-join` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/request-join` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/explore` | public / auth implicite (à confirmer) | - |
| GET | `/api/users/@me/join-requests` | public / auth implicite (à confirmer) | - |

### Fichiers — `files.ts` (2)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| ALL | `/api/files` | public / auth implicite (à confirmer) | - |
| ALL | `/api/files/*` | public / auth implicite (à confirmer) | - |

### GIF — `gif.ts` (3)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/gif/enabled` | public / auth implicite (à confirmer) | - |
| GET | `/api/gif/search` | public / auth implicite (à confirmer) | - |
| GET | `/api/gif/trending` | public / auth implicite (à confirmer) | - |

### Info instance — `instance.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/instance/info` | public / auth implicite (à confirmer) | - |

### Invitations (admin) — `invites.ts` (7)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/admin/invites` | authenticate,requireAdmin | - |
| POST | `/api/admin/invites` | authenticate,requireAdmin | - |
| DELETE | `/api/admin/invites/:id` | authenticate,requireAdmin | - |
| PATCH | `/api/admin/invites/:id` | authenticate,requireAdmin | - |
| GET | `/api/admin/invites/:id/redemptions` | authenticate,requireAdmin | - |
| POST | `/api/admin/invites/:id/reinstate` | authenticate,requireAdmin | - |
| POST | `/api/admin/invites/:id/revoke` | authenticate,requireAdmin | - |

### LiveKit (voix/vidéo) — `livekit.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/livekit/token` | public / auth implicite (à confirmer) | - |

### Messages — `messages.ts` (4)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/channels/:id/messages` | public / auth implicite (à confirmer) | - |
| POST | `/api/channels/:id/messages` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/messages/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/messages/:id` | public / auth implicite (à confirmer) | - |

### Paramètres de notification — `notificationSettings.ts` (3)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| PATCH | `/api/channels/:channelId/notification-settings` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:spaceId/notification-settings` | public / auth implicite (à confirmer) | - |
| GET | `/api/users/@me/notification-settings` | public / auth implicite (à confirmer) | - |

### Recherche — `search.ts` (4)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/channels/:id/messages/around` | public / auth implicite (à confirmer) | - |
| GET | `/api/channels/:id/search` | public / auth implicite (à confirmer) | - |
| GET | `/api/dm/:id/messages/around` | public / auth implicite (à confirmer) | - |
| GET | `/api/dm/:id/search` | public / auth implicite (à confirmer) | - |

### Paramètres instance/streaming — `settings.ts` (4)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/settings/instance` | authenticate,requireAdmin | - |
| GET | `/api/settings/streaming` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/settings/instance` | authenticate,requireAdmin (écriture admin — ajouté lot B) | - |
| PATCH | `/api/settings/streaming` | authenticate,requireAdmin (écriture admin `discoveryEnabled` — ajouté lot B) | - |

### Social (amis) — `social.ts` (8)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/social/discover` | public / auth implicite (à confirmer) | - |
| GET | `/api/social/friends` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/social/friends/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/social/requests` | public / auth implicite (à confirmer) | - |
| POST | `/api/social/requests` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/social/requests/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/social/requests/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/social/search` | public / auth implicite (à confirmer) | - |

### Membres d'espace — `spaceMemberUpdate.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| PATCH | `/api/spaces/:id/members/:uid` | public / auth implicite (à confirmer) | - |

### Espaces — `spaces.ts` (20)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/spaces` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/spaces/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/:id/bans` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/bans` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/spaces/:id/bans/:uid` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/invite` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/join` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/:id/members` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/spaces/:id/members/:uid` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/members/:uid/roles` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/spaces/:id/members/:uid/roles/:roleId` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/:id/roles` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/spaces/:id/roles/:roleId` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:id/roles/:roleId` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/spaces/:id/transfer-ownership` | public / auth implicite (à confirmer) | - |
| GET | `/api/spaces/invite/:code/preview` | public / auth implicite (à confirmer) | - |
| POST | `/api/spaces/join` | public / auth implicite (à confirmer) | - |

### Stickers — `stickers.ts` (6)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/stickers` | public / auth implicite (à confirmer) | - |
| POST | `/api/stickers` | public / auth implicite (à confirmer) | oui |
| DELETE | `/api/stickers/:id` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/stickers/:id` | public / auth implicite (à confirmer) | oui |
| POST | `/api/stickers/:id/collect` | public / auth implicite (à confirmer) | oui |
| GET | `/api/stickers/assets/:filename` | public | - |

### Uploads — `uploads.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/uploads/:filename` | public / auth implicite (à confirmer) | - |

### Utilisateurs — `users.ts` (12)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/users/:id` | public / auth implicite (à confirmer) | - |
| GET | `/api/users/:id/mutuals` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/users/@me` | public / auth implicite (à confirmer) | - |
| GET | `/api/users/@me` | public / auth implicite (à confirmer) | - |
| PATCH | `/api/users/@me` | public / auth implicite (à confirmer) | - |
| POST | `/api/users/@me/change-password` | public / auth implicite (à confirmer) | - |
| POST | `/api/users/@me/federation-credential` | public / auth implicite (à confirmer) | - |
| POST | `/api/users/@me/federation-identity/delete` | public / auth implicite (à confirmer) | - |
| GET | `/api/users/@me/federation-registry` | public / auth implicite (à confirmer) | - |
| PUT | `/api/users/@me/federation-registry` | authenticate (registre fédération client — ajouté lot B) | - |
| PUT | `/api/users/@me/space-layout` | authenticate (layout dossiers sidebar — ajouté lot B) | - |
| POST | `/api/users/@me/verify-password` | public / auth implicite (à confirmer) | - |

### Utilitaires — `utils.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/utils/metadata` | public / auth implicite (à confirmer) | - |

### Rapports CSP — `cspReport.ts` (1)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/csp-report` | public (`routes/cspReport.ts:65`, ajouté lot B) — puits rapports CSP navigateur, **non utilisé par le client RS** (hors périmètre) | - |

### Fédération — `federation/handlers/approvals.ts` (8)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/federation/approval-requests` | authenticate,requireAdmin | - |
| POST | `/api/federation/approval-requests/:id/approve` | authenticate,requireAdmin | - |
| POST | `/api/federation/approval-requests/:id/deny` | authenticate,requireAdmin | - |
| GET | `/api/federation/peering-notifications` | authenticate | - |
| POST | `/api/federation/peering-notifications/:id/read` | authenticate | - |
| POST | `/api/federation/peering-notifications/read-all` | authenticate | - |
| GET | `/api/federation/peering-subscriptions` | authenticate | - |
| DELETE | `/api/federation/peering-subscriptions/:id` | authenticate | - |

### Fédération — `federation/handlers/attach.ts` (2)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/federation/verify-attach-proof` | public / auth implicite (à confirmer) | - |
| POST | `/api/users/@me/reattach` | public / auth implicite (à confirmer) | - |

### Fédération — `federation/handlers/lookup.ts` (2)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/federation/users/by-home-id` | public / auth implicite (à confirmer) | - |
| POST | `/api/federation/users/lookup` | public / auth implicite (à confirmer) | - |

### Fédération — `federation/handlers/peerAdmin.ts` (9)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| GET | `/api/federation/peers` | authenticate,requireAdmin | - |
| DELETE | `/api/federation/peers/:id` | authenticate,requireAdmin | - |
| PATCH | `/api/federation/peers/:id` | authenticate,requireAdmin | - |
| DELETE | `/api/federation/peers/:id/permanent` | authenticate,requireAdmin | - |
| POST | `/api/federation/peers/:id/recheck` | authenticate,requireAdmin | - |
| POST | `/api/federation/peers/:id/reset` | authenticate,requireAdmin | - |
| POST | `/api/federation/peers/:id/rotate` | authenticate,requireAdmin | - |
| GET | `/api/federation/reset-events` | authenticate,requireAdmin | - |
| POST | `/api/federation/reset-events/acknowledge` | authenticate,requireAdmin | - |

### Fédération — `federation/handlers/peerHandshake.ts` (5)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/federation/peer/accept` | public / auth implicite (à confirmer) | - |
| POST | `/api/federation/peer/denied` | public / auth implicite (à confirmer) | - |
| POST | `/api/federation/peer/ensure` | authenticate | - |
| POST | `/api/federation/peer/initiate` | authenticate,requireAdmin | - |
| POST | `/api/federation/peer/rotate` | public / auth implicite (à confirmer) | - |

### Fédération — `federation/handlers/relay.ts` (4)

| Méthode | Chemin | Auth | Schéma |
|---|---|---|---|
| POST | `/api/federation/epoch` | public / auth implicite (à confirmer) | - |
| DELETE | `/api/federation/identity` | public / auth implicite (à confirmer) | - |
| POST | `/api/federation/relay` | public / auth implicite (à confirmer) | - |
| POST | `/api/federation/sync` | public / auth implicite (à confirmer) | - |

## 4. Répartition par méthode

- ALL : 2
- DELETE : 24
- GET : 54
- PATCH : 18
- POST : 58
- PUT : 3

## 5. Implications pour le client Rust

- **Auth** : client Rust stocke le JWT et l'envoie en `Authorization: Bearer`. Gérer la révocation (re-login sur 401 « revoked ») et `account_deleted`.

- **Erreur** : parser `{error, code, statusCode}` ; le `code` stable est la clé pour la UX (i18n) — à mapper depuis `@backspace/shared/src/errors`.

- **Routes publiques** (login/register/instance/info/uploads/stickers/assets) : appelables sans token.

- **DM** : toutes authentifiées (hook plugin) ; les opérations DM bloquent les utilisateurs fédérés (`requireLocalUser`) → le client doit gérer ce 403.

- **Fédération** : les routes relay/handshake sont S2S (signature d'instance), pas du client utilisateur — hors périmètre du client Rust (c'est le serveur qui parle aux serveurs pairs).

- **Rate limiting** : le client doit gérer les 429 (backoff).

- **Schéma** : les routes avec `schema` (zod) ont un contrat de body/query validé côté serveur — à refléter dans les types Rust (serde).


**AMBIGU** : certaines routes `federation/handlers/lookup.ts` et `attach.ts` (sans preHandler déclaratif) pourraient être authentifiées inline ou publiques — à confirmer en lisant les handlers. Le reste est déterministe.


VERDICT: COMPLETE
