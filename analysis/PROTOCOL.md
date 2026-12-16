# PROTOCOL — Référence protocole Backspace (client RS)

Source : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe` (v1.12.0).
Ce document consolide les analyses détaillées : `analysis/protocol-rest.md` (166 routes — 159 initiales + 7 ajoutées lot B), `analysis/protocol-ws.md`, `analysis/protocol-auth.md`. Il sert de référence unique pour le client Rust.

## 1. Vue d'ensemble

- **Transport REST** : HTTP/JSON, base `/api`, serveur Fastify. Authentification par `Authorization: Bearer <jwt>`.
- **Transport temps réel** : WebSocket `GET /ws`, messages JSON, une connexion par client.
- **Fédération** : instances s'échangent messages/présence/amitiés via un relais S2S HMAC signé. Le client est « origin-aware » (chaque ressource appartient à une instance d'origine).
- **Uploads** : protocole tus (resumable) sur `/api/files`.

## 2. Authentification

- **JWT HS256**, secret serveur. Payload `{ userId, username, iat }`. Header `Authorization: Bearer`.
- Révocation : le serveur recharge l'utilisateur à chaque requête ; rejette si `isDeleted` ou `iat < passwordChangedAt/1000`. Expiry configurable.
- **bcrypt** pour les mots de passe (`config.passwordHashCost`).
- Hooks serveur : `authenticate`, `requireAdmin`, `requireLocalUser` (préHandler déclaratif par route, pas de décorateur global).
- Statut `online` fixé uniquement par le chemin WS (auth handshake), pas par le login REST.
- Erreurs uniformes : `{ error, code, statusCode }`, `code` stable depuis `@backspace/shared/src/errors` (ex. `unauthorized` 401, `forbidden` 403, `account_deleted` 401).

### Endpoints auth (`routes/auth.ts`)
- `POST /api/auth/register` — corps `{ username, password, displayName, avatarColor, homeInstance, homeUserId }` ; gates registrationOpen/federatedRegistrationOpen ; invite token ; premier user = admin.
- `POST /api/auth/login` — `{ username, password }` ; lookup normalisé minuscules ; relais fédération vers l'instance d'origine.
- `GET /api/auth/check-username` — réponse `{ available, reason, code }`.
- `GET /api/auth/check-invite` — bouclier anti-énumération.
- `POST /api/auth/attach-proof` — ré-attach compte fédération détaché (natif uniquement, TTL 60s).

## 3. WebSocket (`GET /ws`)

- **Handshake** : après upgrade, le client doit envoyer **dans les 10 secondes** `{ type: 'auth', token: '<jwt>', client?: 'web'|'desktop'|'mobile' }`. Le serveur valide le JWT puis répond `ready`.
- **Heartbeat** : ping serveur toutes les 30 s (frames ping RFC 6455) ; connexion morte après ~65 s ; client peut envoyer `ping` → `pong`.
- **Activité** : `auth` écrit `users.last_client` et `users.last_active_day`.
- Implémentation : `packages/server/src/ws/{handler.ts, events.ts, presence.ts, channelPoke.ts, channelUnreadCounts.ts}` ; source autoritaire `docs/systems/websocket.md`.

### Événements clés (non exhaustif — voir protocol-ws.md)
- Présence : `presence_update`, `user_updated`.
- Messages : `message_create`, `message_edit`, `message_delete`, `reaction_add`, `reaction_remove`, `typing_start`, `embeds_resolved`, `channel_poke`, `channel_ack`, `mark_unread`.
- DM : `dm_message_create/edit/delete`, `dm_channel_created/closed/updated`, `dm_member_added/removed`, `dm_owner_updated`, `dm_typing_stop`, `dm_call_*`.
- Voix : `voice_join`, `voice_leave`, `voice_state_update`, `voice_status`, `voice_space_mute/deafen`, `voice_move`, `voice_disconnect`.
- Social : `friend_request_received/accepted/declined/cancelled`, `friend_removed`.
- Space : `space_access_changed`, `channel_layout_updated`, `space_layout_updated`, `notification_settings_updated`.
- Activités : `activity_update` (ephemeral, jamais persisté).

## 4. REST — domaines (166 routes, voir protocol-rest.md)

| Domaine | Fichier | Routes | Auth |
|---|---|---|---|
| Auth | auth.ts | 5 | public (login/register/check) |
| Spaces | spaces.ts | 20 | authenticate |
| Channels | channels.ts | 13 | authenticate |
| Messages | messages.ts | 4 | authenticate |
| DM | dm.ts | 14 | hook plugin-level authenticate |
| Social | social.ts | 8 | authenticate |
| Users | users.ts | 10 | authenticate |
| Invites | invites.ts | 7 | authenticate |
| Search | search.ts | 4 | authenticate |
| Admin | admin.ts | 12 | authenticate + requireAdmin |
| AdminTelemetry | adminTelemetry.ts | 3 | requireAdmin |
| AdminUpdates | adminUpdates.ts | 1 | requireAdmin |
| Files | files.ts | 2 (`ALL /api/files`, `ALL /api/files/*`) | Bearer inline |
| Uploads | uploads.ts | 1 | public (`/api/uploads/:filename`) |
| LiveKit | livekit.ts | 1 (`POST /api/livekit/token`) | authenticate |
| Settings | settings.ts | 2 | authenticate/admin |
| NotificationSettings | notificationSettings.ts | 3 | authenticate |
| Directory | directory.ts | 1 | public |
| Instance | instance.ts | 1 (`GET /api/instance/info`) | public |
| Utils | utils.ts | 1 | authenticate |
| Fédération | federation/handlers/* | peerHandshake 5, relay 4, attach, lookup, s2sAuth, approvals, profile, dmChannels | authenticateS2SPeer / mixed |

Hors inventaire : `GET /api/health`, notFoundHandler `/api/` et `/ws`, rate-limit `@fastify/rate-limit`.

## 5. Uploads (tus)

- `@tus/server` + `@tus/file-store`, endpoint `/api/files` (et `/api/files/*`). Auth Bearer inline (pas de preHandler). Ownership guard. Rate 30/min.
- Service fichiers : `GET /api/uploads/:filename` (public).
- Client web : `tus-js-client`. **Client Rust** : à porter (pas de SDK tus officiel) via reqwest + protocole tus.

## 6. Fédération (S2S)

- **Auth S2S** : `authenticateS2SPeer` (`routes/federation/handlers/s2sAuth.ts:77`) — headers signés HMAC + nonce.
- **Handlers** : peerHandshake (establishment), relay (relay événements/messages), syncPage, approvals (peering), attach (ré-attach), lookup, signedResponse.
- **Epoch guard** : `fetchPeerEpoch` protège contre le reset d'incarnation.
- **Client** : origin-aware (`getApiForOrigin`, `instanceStore`, `federationStore`) ; fan-out explore/directory ; layout LWW.
- Relay événements : messages, présence, amitiés (5 events amis), space_invite.

## 7. Implications client Rust

- Client HTTP : reqwest (rustls) + JWT Bearer ; gérer les erreurs `code` stables.
- Client WS : tokio-tungstenite ; handshake auth < 10 s ; heartbeat ; reconnexion avec re-sync.
- Origin-aware : chaque ressource porte son instance d'origine ; router les requêtes vers la bonne instance.
- Uploads : porter le protocole tus.
- Sécurité : stocker le token dans le keyring ; pas de secrets en clair.

VERDICT: COMPLETE — consolidation des 3 analyses protocole (REST 159 routes, WS, auth/uploads/fédération).