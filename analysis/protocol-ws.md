# Protocole WebSocket Backspace

Source : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Référence autoritaire : `docs/systems/websocket.md` ; implémentation : `packages/server/src/ws/handler.ts`, `ws/events.ts`, `ws/presence.ts`, `ws/channelPoke.ts`, `ws/channelUnreadCounts.ts`.

## 1. Transport et connexion

- **Endpoint : `GET /ws`** (upgrade WebSocket). Transport : **messages JSON** sur une seule connexion par client.
- Serveur : Fastify + `@fastify/websocket` (+ `ws`). Enregistré `index.ts:183`.
- **Authentification** : le client se connecte puis envoie, **dans les 10 secondes**, `{ type: 'auth', token: '<jwt>', client?: 'web'|'desktop'|'mobile' }`. `client` optionnel (défaut `web`). Le serveur valide le JWT (rejette utilisateurs supprimés et tokens émis avant `passwordChangedAt`), puis répond avec l'événement **`ready`**.
- **Heartbeat** : le serveur ping toutes les 30 s (frames ping RFC 6455) ; les connexions mortes sont détectées après ~65 s. Le client peut envoyer `ping` → reçoit `pong`.
- **Activité** : le message `auth` écrit `users.last_client` et `users.last_active_day` ; le premier pong de chaque jour UTC par connexion rafraîchit `last_active_day` (précision jour, écriture sautée si déjà à jour).

## 2. Payload `ready` (état client complet à la connexion)

```
{ type:'ready', user, spaces[] (avec channels+members, isPrivate), dmChannels[],
  folders?, spaceLayout?, layoutUpdatedAt?, voiceStates?, voiceChannelElapsedSeconds?,
  voiceUserStates?, spaceVoiceStates?, readStates?, supportsPoke?, unreadCounts?,
  activeCalls?, userActivities?, userActivityIdentities?, rejectedPeerOrigins[],
  awaitingApprovalPeerOrigins[], pendingApprovalCount }
```
- `supportsPoke` : `true` si l'instance gère `channel_poke` (absent avant 1.11).
- `unreadCounts` : non-lus par canal comptable + DM ouverts, **plafonné à 100** (absent avant 1.9.1).
- Rôles : `roles` portent les champs d'affichage pour chaque membre, `permissions` seulement si l'utilisateur a `MANAGE_ROLES` ; `members[].roles` champs d'affichage uniquement.
- **Utilisateurs fédérés** (`homeInstance` défini) : le ready porte leurs DM de cette instance (copies avec `federatedId`), `readStates` filtré, DM avec messages sans read state initialisé au dernier message.

## 3. Événements Client → Serveur

### Messages (espace)
| type | champs | notes |
|---|---|---|
| `message_create` | channelId, content, replyToId? | SEND_MESSAGES ; MENTION_EVERYONE pour `@everyone`/`@here`/rôle ; replyToId dans le même canal |
| `message_edit` | messageId, content | auteur seul ; MENTION_EVERYONE si ajout d'une mention de masse ; message système non editable (`system_message_immutable`) |
| `message_delete` | messageId | auteur ou MANAGE_MESSAGES |
| `channel_poke` | channelId, targetUserId | VIEW_CHANNEL + SEND_MESSAGES ; 5/min/acteur |
| `typing_start` | channelId | auto-expiration 5 s |

### Messages DM
| type | champs | notes |
|---|---|---|
| `dm_message_create` | dmChannelId, content?, attachments?, replyToId? | membre ; **5 msg / 5 s / adresse client** (`rate_limited`) ; mêmes règles que la route REST |
| `dm_message_edit` | messageId, content | auteur seul ; système non editable |
| `dm_message_delete` | messageId | membre, auteur seul |
| `dm_typing_start` | dmChannelId | auto-expiration 5 s |

*Note : le client web envoie ces actions via REST, pas via ces événements.* Chaque refus → `error` avec code, sur le socket émetteur seulement.

### Réactions (espace + DM, auto-détecté)
| type | champs | notes |
|---|---|---|
| `reaction_add` | messageId, emoji | ADD_REACTIONS (espace) ; emoji natif ou sticker (`sticker:<url>`) ; 1 réaction/user/emoji (doublon ignoré) |
| `reaction_remove` | messageId, emoji | reactions propres seulement |

### État de lecture
| type | champs | notes |
|---|---|---|
| `channel_ack` | channelId, messageId | lu jusqu'au message (snowflake numérique requis) |
| `mark_unread` | channelId, messageId | `'0'` = tout marquer non-lu |

### Présence & activité
| type | champs | notes |
|---|---|---|
| `presence_update` | status: online/idle/dnd | même chemin que `PATCH /api/users/@me {status}` |
| `activity_update` | activities: Activity[] | rate-limit 3 s, respecte showActivity |

### Voix (canaux d'espace)
| type | champs | notes |
|---|---|---|
| `voice_join` | channelId | CONNECT ; une room/user ; guard « device switch » (ancien socket displaced) |
| `voice_leave` | (none) | quitte la voix détenue sur cette instance |
| `voice_status` | isMuted, isDeafened, isCameraOn, isScreenSharing | serveur applique mute/deafen space + permission |

### Modération voix
| type | champs | permission |
|---|---|---|
| `voice_space_mute` | userId, muted | MUTE_MEMBERS |
| `voice_space_deafen` | userId, deafened | DEAFEN_MEMBERS |
| `voice_move` | userId, targetChannelId | MOVE_MEMBERS |
| `voice_disconnect` | userId | DISCONNECT_MEMBERS |

*Les quatre exigent aussi que l'acteur surclasse la cible (hiérarchie de rôles) ; refus → `error` `role_hierarchy`.*

### Appels DM
| type | champs | notes |
|---|---|---|
| `dm_call_start` | dmChannelId | timeout auto 60 s ; `dm_call_in_progress` si appel en cours ; `not_dm_member` ; relaye S2S aux pairs |
| `dm_call_accept` | dmChannelId?, federatedCallId? | ringing→active ; late join ; refus codés (`dm_call_not_found`, `not_dm_member`, `validation_failed`) |
| `dm_call_reject` | dmChannelId?, federatedCallId? | 1-1 : fin d'appel ; groupe : arrêt seulement la sonnerie de l'émetteur |
| `dm_call_end` | dmChannelId?, federatedCallId? | 1-1 : fin ; groupe : retire l'émetteur ; fin au dernier participant |

### Système
| type | champs |
|---|---|
| `auth` | token, client? |
| `ping` | — (réponse `pong`) |

## 4. Événements Serveur → Client

### Système
| type | champs | portée |
|---|---|---|
| `ready` | (payload ci-dessus) | user |
| `pong` | — | user |
| `error` | message, code?, details?, dmChannelId? | user ; `details` remplit les placeholders du code (comme un corps HTTP) ; refus d'appels/DM/poke → socket émetteur seul |

### Messages (espace) — diffusés via `sendToChannel` (VIEW_CHANNEL)
`message_created` (message: MessageWithUser, avec `mentionEveryone`/`mentionRoleIds`), `message_updated`, `message_deleted`, `typing`, `reaction_added` (reaction inclut user), `reaction_removed`, `embeds_resolved`, `channel_poke` (message type `system`).

### Messages DM — `sendToDmMembers`
`dm_message_created`, `dm_message_updated`, `dm_message_deleted`, `dm_typing`, `dm_typing_stop`, `dm_embeds_resolved`.

### État de lecture
`channel_ack`, `mark_unread` (sync multi-onglets), `channel_unread_count` (counts: Record<channelId,number>, suit l'événement qui a bougé le compte).

**Non-lus** : l'instance hébergeant le canal/DM compte ; plafond 100 (« 99+ ») ; snapshot `ready.unreadCounts` ; follow-up `channel_unread_count` après `message_created/deleted`, `dm_message_created/deleted`, `channel_ack/mark_unread`, `channel_updated`, `dm_channel_created`. Les lignes système d'espace (pokes) ne comptent pas.

### Présence & activité
`presence_update` (userId, status, activities?, homeUserId?, homeInstance? — amis + co-membres DM + co-membres espace + soi ; relay S2S pour les stubs fédérés), `user_updated`.

### Gestion espace/canal
`space_updated`, `member_joined`, `member_updated`, `member_left`, `member_banned`, `channel_created`, `channel_updated`, `channel_deleted`, `category_created`, `category_updated`, `category_deleted`, `channel_layout_updated`, `space_access_changed`, `space_layout_updated`, `notification_settings_updated`.

### Gestion canal DM
`dm_channel_created`, `dm_channel_closed`, `dm_member_added`, `dm_member_removed`, `dm_owner_updated`.

### Voix
`voice_state_update` (join/leave), `voice_status_update`, `space_voice_state` (snapshot voix par espace, push à l'adhésion mid-session et après changement d'accès), `voice_space_muted`, `voice_space_deafen`, `voice_permission_muted`, `voice_moved`, `voice_disconnected` (reason: `displaced`/`session_closed`/`rejected`).

### Appels DM
`dm_call_incoming` (dmChannelId?, federatedCallId, callerId, callerName, callOrigin?, livekitUrl?, livekitToken?), `dm_call_accepted` (answeredBy?), `dm_call_rejected`, `dm_call_ended`, `dm_call_undeliverable` (phase: start/accept/reject/end/host_unreachable, failures[] avec reasons, terminal).

### Social
`friend_request_received`, `friend_request_accepted`, `friend_request_declined`, `friend_request_cancelled`, `friend_removed`.

### Découverte
`join_request_received`, `join_request_accepted`, `join_request_declined`.

### Fédération
`federation_file_rejected`, `federation_approval_request_received`, `federation_peer_reset_detected`, `peering_subscription_changed`, `peering_notification_received`.
**S2S relay-only (pas un événement client direct)** : `read_state_update` (relay peer-à-peer ; l'instance réceptrice upsert le read state puis émet un `channel_ack` local).

## 5. Gestion d'erreurs

- `error` **avec `code`** = refus de quelque chose que l'utilisateur vient de faire → affiché en toast dans la langue de l'utilisateur (`describeErrorCode`, avec `details`). Codes vus : `missing_permission`, `role_hierarchy`, `dm_call_in_progress`, `not_dm_member`, `validation_failed`, `dm_call_not_found`, `rate_limited`, `recipient_deleted`, `system_message_immutable`, `content_too_long`, etc.
- `error` **sans `code`** = seulement loggé.
- Les refus d'appels/DM/poke vont au **socket émetteur seul** (les autres sessions n'ont pas agi).

## 6. Implications pour le client Rust

1. **Connexion unique `/ws`** : message `auth` (JWT) dans les 10 s, gestion du `ready` (état complet), heartbeat (ping 30 s / pong).
2. **Client d'événements** : enum `ClientEvent` (envoi) et `ServerEvent` (reçu) — sérialisation JSON (serde). Reconnexion avec re-auth.
3. **État local** : reconstruire l'état depuis `ready` (spaces, dmChannels, voiceStates, unreadCounts, readStates) puis appliquer les deltas WS.
4. **Non-lus** : gérer `channel_unread_count` + snapshot `ready.unreadCounts` (plafond 100).
5. **Voix/appels** : signaling WS (`voice_*`, `dm_call_*`) + LiveKit (token via `dm_call_incoming.livekitToken` / REST `/api/livekit/token`).
6. **Fédération** : événements fédération + `read_state_update` S2S ; client origin-aware.
7. **Erreurs codées** : mapper `ErrorCode` → messages i18n (déjà dans `protocol-rest.md` / i18n).
8. **Compatibilité versions** : `supportsPoke`/`unreadCounts` absents sur anciennes instances → dégrader gracieusement.

**AMBIGU** : le détail des reasons `dm_call_undeliverable` et la matrice phase×terminal est dans `docs/systems/voice.md` (non intégralement repris ici) ; le relay S2S exact (payloads) est dans `docs/systems/federation.md`.

VERDICT: COMPLETE