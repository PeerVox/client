# Matrice de parité fonctionnelle — Backspace → Client RS

Source : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Méthode : chaque ligne = une fonctionnalité source, son contrat réseau (REST/WS), la priorité V1 proposée, et l'état de couverture par l'analyse. Priorités : **P0** = cœur V1 indispensable ; **P1** = V1 importante ; **P2** = reportable V2+.

> Cette matrice est construite **en direct** (les agents de parité ont échoué). Elle consolide : `protocol-rest.md` (159 routes), `protocol-ws.md`, `protocol-auth.md`, `web-client.md`, `desktop-native.md`, `rust-stack.md`, et les docs `spaces.md` / `permissions.md` (lus intégralement). Les docs restants (dm-system, voice, social, admin, directory, search, embeds, sounds, activity-presence, message-list, localization, mobile-ui, project-hub) sont enrichis dans les sections ci-dessous au fil des lectures.

## 1. Auth & session — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Register (local/fédéré) | `POST /api/auth/register` | P0 | gates registrationOpen/federatedRegistrationOpen, invite token, format `user@domain` fédération, premier user = admin |
| Login | `POST /api/auth/login` | P0 | bcrypt, self-heal fédération epoch-gated |
| JWT | `Authorization: Bearer`, HS256 | P0 | révocation par `passwordChangedAt`, expiry configurable |
| check-username | `GET /api/auth/check-username` | P1 | réponse `{available, reason, code}` |
| check-invite | `GET /api/auth/check-invite` | P1 | bouclier énumération collapsed |
| attach-proof (fédération) | `POST /api/auth/attach-proof` | P2 | ré-attach compte détaché, natif uniquement, TTL 60s |
| Session / logout / reset stores | (client) | P0 | `authStore.resetUserStores`, purge explore/directory |
| Stockage token sécurisé | (client) | P0 | keyring Rust (cf. rust-stack) |

## 2. Spaces — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Créer un space | `POST /api/spaces` | P0 | transaction atomique : space + owner + catégories text/voice + channels general/voice + rôle @everyone |
| Lister mes spaces | `GET /api/spaces` | P0 | |
| Détail space | `GET /api/spaces/:id` | P0 | `SpaceWithChannelsAndMembers`, canaux filtrés VIEW_CHANNEL, rôles façonnés selon MANAGE_ROLES |
| Modifier space | `PATCH /api/spaces/:id` | P0 | MANAGE_SPACE ; ownerTitle owner-only ; directoryListed |
| Supprimer space | `DELETE /api/spaces/:id` | P0 | owner only, transaction + suppression fichiers |
| Transférer propriété | `PATCH /api/spaces/:id/transfer-ownership` | P1 | owner only, `space_access_changed` |
| Owner title | `PATCH /api/spaces/:id {ownerTitle}` | P2 | heading groupe owner, `hostKeepsOwnerTitle` |
| Visibilités | public / request / private | P0 | pilote discovery + join |

## 3. Invites & join — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Générer invite code | `POST /api/spaces/:id/invite` | P0 | CREATE_INVITE, code permanent 8 hex |
| Join par code | `POST /api/spaces/:id/join`, `POST /api/spaces/join` | P0 | `inviteJoinRefusal` : banned/already_member/join_request_required |
| Public join | `POST /api/spaces/:id/public-join` | P0 | visibility=public, répond SpaceWithChannelsAndMembers |
| Join request | `POST /api/spaces/:id/request-join` | P0 | visibility=request, rate 5/min, message 500 |
| Lister/décider requests | `GET /api/spaces/:id/join-requests`, `PATCH .../:requestId` | P1 | owner/MANAGE_SPACE, accept atomique |
| Mes requests | `GET /api/users/@me/join-requests` | P1 | multi-instance fan-out |
| Invite preview | `GET /api/spaces/invite/:code/preview` | P1 | public, snapshot space |
| Invite DM (carte) | `POST /api/dm/space-invite` | P1 | relay S2S, `event: 'space_invite'` |
| Parser invite | (client) `inviteParser.ts` | P0 | code brut / URL / `code@host` |
| JoinPage 6 phases | (client) | P1 | preview/connect/fallback/other-instance/already-member/request-sent |

## 4. Channels & categories — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Créer channel (text/voice) | `POST /api/spaces/:id/channels` | P0 | MANAGE_CHANNELS, normalizeChannelName/Topic, répond avec myPermissions |
| Modifier channel | `PATCH /api/channels/:id` | P0 | MANAGE_CHANNELS (contexte override), categoryId change → broadcastOverrideChange |
| Supprimer channel | `DELETE /api/channels/:id` | P0 | déconnexion voix, cascade messages, fichiers |
| Catégories CRUD | `POST/PATCH/DELETE /api/spaces/:id/categories`, `/api/categories/:id` | P0 | MANAGE_CHANNELS, normalizeCategoryName |
| Réordonner layout | `PATCH /api/spaces/:id/channel-layout` | P0 | transaction, broadcastChannelLayout per-user |
| Overrides channel/category | `GET/PUT/DELETE /api/channels/:id/overrides`, `/api/categories/:id/overrides` | P0 | MANAGE_ROLES, version conflict (409), held-bits |
| Drag-and-drop | (client) `useDragManager.ts` | P1 | channel/category/voiceUser |

## 5. Permissions & rôles — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Bits de permission (22 bits) | `shared/permissions.ts` | P0 | ADMINISTRATOR…DISCONNECT_MEMBERS ; stored decimal string |
| Résolution computePermissions | (serveur) | P0 | owner/admin → ALL ; membership gate ; @everyone + rôles ; overrides 3 tiers |
| Hiérarchie de rôles | (partagé) `canActOnMember`/`topRolePosition` | P0 | rank strict pour modérer ; owner/admin exempt ; ADMINISTRATOR ne exempte pas |
| Held-bits rule | (partagé) `roleBitsChangeRefusal` | P0 | seuls les bits possédés commutables |
| Créer/modifier/supprimer rôle | `POST/PATCH/DELETE /api/spaces/:id/roles[/:rid]` | P0 | MANAGE_ROLES, position, version conflict |
| Assigner rôles à membre | `PATCH /api/spaces/:id/members/:uid`, `POST/DELETE .../roles[/:roleId]` | P0 | MANAGE_ROLES, hiérarchie |
| Nickname membre | `PATCH /api/spaces/:id/members/:uid {nickname}` | P1 | normalizeMemberNickname 32 UTF-16 |
| Client gating | (client) `roleHierarchy.ts` | P0 | lire permission au même scope que la route |
| Mass mentions (@everyone/@here/rôle) | bit 15 MENTION_EVERYONE | P1 | stamp mentionEveryone/mentionRoleIds, splitMentions |
| Vue données rôles/overrides | (serveur) `permissionDataView.ts` | P0 | rolesForViewer selon MANAGE_ROLES |

## 6. Membership — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Leave / kick | `DELETE /api/spaces/:id/members/:uid` | P0 | self-leave (sauf owner), kick KICK_MEMBERS + hiérarchie |
| Ban | `POST /api/spaces/:id/bans` | P0 | BAN_MEMBERS, hiérarchie, transaction |
| Unban | `DELETE /api/spaces/:id/bans/:uid` | P1 | BAN_MEMBERS |
| Lister bans | `GET /api/spaces/:id/bans` | P1 | BAN_MEMBERS |

## 7. Messages (espace) — P0

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Envoyer message | REST `POST /api/channels/:id/messages` + WS `message_create` | P0 | SEND_MESSAGES, replyToId même canal, mass mention gate |
| Éditer message | REST `PATCH /api/messages/:id` + WS `message_edit` | P0 | auteur seul, system_message_immutable |
| Supprimer message | REST `DELETE /api/messages/:id` + WS `message_delete` | P0 | auteur ou MANAGE_MESSAGES |
| Réactions | WS `reaction_add`/`reaction_remove` | P0 | ADD_REACTIONS, emoji natif ou `sticker:<url>`, 1/user/emoji |
| Typing | WS `typing_start` | P1 | auto-expiration 5s |
| Channel poke | WS `channel_poke` | P1 | VIEW_CHANNEL+SEND_MESSAGES, 5/min/acteur, message système |
| Read states / ack | WS `channel_ack`/`mark_unread` | P0 | snowflake, non-lus plafond 100 |
| Embeds résolus | WS `embeds_resolved` | P1 | voir embeds.md |
| Reply confinement | (serveur) `isReplyTargetInChannel` | P0 | même canal, auteur, pas de système |

## 8. DM — P0 (dm-system.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Liste DM | `GET /api/dm` | P0 | exclut closed=1/deleted ; tri par lastMessage.createdAt desc |
| Créer 1-on-1 | `POST /api/dm` `{userId}` ou `{homeUserId,homeInstance}` | P0 | clé `oneOnOneKey` = SHA-256(sorted homeIds).slice(0,32) ; findOrCreateOneOnOne |
| Créer groupe | `POST /api/dm/group` `{users[],fromDmChannelId?}` | P0 | min 2 users, max 10 membres, amitié requise ; clé UUID mintée |
| Type canal | ownerId NULL=1-on-1 ; set=groupe | P0 | invariant : ownerId jamais NULL sur groupe |
| Envoyer msg | `POST /api/dm/:id/messages` + WS `dm_message_create` | P0 | rate 5msg/5s ; replyToId même canal ; attachments ownership |
| Éditer msg | `PATCH /api/dm/messages/:id` + WS `dm_message_edit` | P0 | auteur only ; system_message_immutable |
| Supprimer msg | `DELETE /api/dm/messages/:id` + WS `dm_message_delete` | P0 | auteur only |
| Réactions DM | WS `reaction_add`/`reaction_remove` | P0 | scope peer check ; dead 1-on-1 drop |
| Typing DM | WS `dm_typing_stop` | P1 | |
| Soft-close/reopen | `DELETE /api/dm/:id` ; reopen auto sur msg/appel | P0 | last-writer-wins sur closed_changed_at |
| Ajouter membre | `POST /api/dm/:id/members` | P1 | amitié requise ; lazy federation setup |
| Leave groupe | `DELETE /api/dm/:id/members` | P1 | transfer owner auto si owner part ; soft-delete si dernier |
| Kick (owner) | `DELETE /api/dm/:id/members/:targetUserId` (+?homeInstance) | P1 | owner only ; eviction voice room |
| Transfer owner | `POST /api/dm/:id/transfer` | P1 | owner only ; local id OU homeUserId+homeInstance |
| Metadata groupe | `PATCH /api/dm/:id` `{name?,icon?}` | P2 | owner only ; system msg name_changed/icon_changed |
| Invite space (carte) | `POST /api/dm/space-invite` | P1 | relay S2S ; `event:'space_invite'` relayable |
| Tombstone (Deleted User) | 1-on-1 conservé read-only ; groupe perd membre | P1 | `isDeadOneOnOne` → 403 recipient_deleted |
| Messages système | member_added/removed, owner_changed, name_changed, icon_changed, space_invite | P1 | `parseDmSystemEvent` ; instance-local creation |
| Owner-only routing | `getOwnerInstanceForDm` → home instance owner | P1 | distinct de getChannelOrigin |
| Pagination | `GET /api/dm/:id/messages` before/limit 1-100 | P0 | ordre chronologique |
| WS state events | dm_channel_created/closed/updated, dm_member_added/removed, dm_owner_updated | P0 | local-only broadcast principle |

## 9. Voix / vidéo — P1 (voice.md lu, sections clés)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Join voice | WS `voice_join {channelId}` | P1 | CONNECT permission, one-room-per-user, voice restrictions (space mute/deafen) |
| Leave voice | WS `voice_leave` | P1 | |
| Voice state | WS `voice_state_update {action:join/leave/...}` | P1 | broadcast space ; channelElapsedSeconds serveur (anti clock-skew) |
| Voice status | WS `voice_status` (mute/deaf/cam/screen) | P1 | |
| Modération voix | WS `voice_space_mute/deafen`, `voice_move`, `voice_disconnect` | P1 | MUTE/DEAFEN/MOVE/DISCONNECT_MEMBERS + hiérarchie |
| DM call | WS `dm_call_start/accept/reject/end/incoming` | P1 | timeout 60s ; relay S2S sync HTTP ; LiveKit ; dm_call_undeliverable |
| LiveKit rooms | token `POST /api/livekit/token` + signaling WS | P1 | SDK LiveKit Rust 0.13 (rust-stack) ; room par voice channel / DM call |
| Device selection | (client) mic/speaker/camera enumerate | P1 | getUserMedia explicite (requestPermission) ; pruneStaleDevices |
| Camera enable | (client) voiceStore.cameraDeviceId | P2 | null = auto-pick LiveKit |
| Screen share | STREAM bit + capture OS | P2 | xcap/ScreenCaptureKit (rust-stack) ; Wayland non couvert par xcap |
| Audio pipeline | AudioManager, SpeakingDetector | P1 | cpal/rodio Rust (rust-stack) ; web-noise-suppressor → à porter |
| Bitrate matrix | shared/constants.ts | P1 | résolutions + bitrate par nombre de participants |

**AMBIGU** : la machine à états complète du dm_call et la surface d'erreur (`dm_call_undeliverable` phases) sont dans voice.md (sections plus bas, non intégralement reprises) ; la capture d'écran Wayland reste un gap (rust-stack).

## 10. Social / amis — P1 (social.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Demande d'ami | `POST /api/social/requests` `{username}` ou `{homeUserId,homeInstance}` | P1 | self-friend prevention, doublons bidirectionnels ; relay `friend_request_create` |
| Accepter/refuser | `PATCH /api/social/requests/:id` `{status}` | P1 | recipient only ; transaction friends+status ; relay update+add |
| Annuler | `DELETE /api/social/requests/:id` | P1 | sender only, pending ; relay cancel |
| Retirer ami | `DELETE /api/social/friends/:id` | P1 | bidirectionnel ; relay remove |
| Liste amis | `GET /api/social/friends` | P1 | Friend[] avec addedAt |
| Liste demandes | `GET /api/social/requests` | P1 | enrichies profil autre partie |
| Découverte | `GET /api/social/discover` q/limit/offset | P1 | discoverable=1, native-only, mutuals ; rate 30/min |
| Recherche users | `GET /api/social/search` q | P1 | limit 10, enrichment client |
| Mutuals | `GET /api/users/:id/mutuals` (+homeUserId) | P1 | amis + spaces mutuels |
| user_updated broadcast | WS `user_updated` | P1 | cibles : space co-members, DM co-members, amis, soi |
| WS social events | friend_request_received/accepted/declined/cancelled, friend_removed | P1 | multi-tab sync |
| Fédération amis | 5 relay events (create/update/cancel/add/remove) | P1 | contextId `friend:sorted:sorted` ; ledger `federation_applied_events` |
| Client socialStore | origin tagging, one entry per person (userKey) | P1 | loadFriends/loadRequests fan-out multi-instance |
| Client discoverStore | fan-out multi-instance, dedup | P1 | waitForAutoConnect |
| FriendsPage tabs | Online/All/Pending/Add Friend/Activity | P1 | Add Friend = dual-mode search+discover |
| UserProfileModal | friendship status par userKey | P1 | About/Mutual tabs, actions contextuelles |

**AMBIGU** : l'auto-promotion en amitié mutuelle quand les deux directions existent n'est PAS implémentée (note produit) ; le « ghost-row risk » des rollbacks est documenté comme acceptable.

## 11. Search — P1 (search.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Recherche canal | `GET /api/channels/:id/search` q/from/has/before/after/offset/limit | P1 | VIEW_CHANNEL+READ_MESSAGE_HISTORY ; LIKE '%q%' |
| Recherche DM | `GET /api/dm/:id/search` mêmes params | P1 | isDmMember() |
| Messages around (jump) | `GET /api/channels/:id/messages/around`, `/api/dm/:id/messages/around` | P1 | messageId + limit (def 50, max 100) ; pivot Snowflake id |
| Filtres | q, from (exact), has:file/image/link, before/after (ISO), offset, limit | P1 | limit clamp [1,50] def 25 |
| Hydratation | users/attachments/reactions/embeds/reply parents batchés | P0 | hydrateChannelMessages/hydrateDmMessages |
|totalCount | renvoyé (COUNT séparé) | P1 | tri createdAt DESC |
| SearchPopover (client) | debounce 300ms, filtres, load-more, federation-aware | P1 | getChannelOrigin/getApiForOrigin ; limit 25 hardcoded |
| Jump-to-message | search result → loadMessagesAround → scroll+highlight | P1 | voir message-list.md |

**AMBIGU** : pas de FTS5 (LIKE only, performance linéaire) ; pas de recherche cross-channel/spaces-wide ; `has:link` sur content (`%http%`), pas la table embeds.

## 12. Admin — P1 (admin.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Auth admin | `authenticate` + `requireAdmin` (isAdmin===1) | P0 | 403 sinon ; isAdmin = colonne user, pas un bit permission |
| Instance info (public) | `GET /api/instance/info` | P0 | name/version/registrationOpen/federatedRegistrationOpen/sourceCodeUrl/commit/instanceId/directory* |
| Settings général | `GET/PATCH /api/settings/instance` | P1 | instanceName, registrationOpen, federatedRegistrationOpen, discoveryEnabled, directoryEnabled, maxUploadSizeMb, federationRelay*, autoAcceptPeering, gifApiKey (maské) |
| Settings streaming | `GET /api/settings/streaming` (auth), `PATCH` (admin) | P1 | bitrate/resolutions/framerates/matrix ; cross-field min<max |
| Storage stats | `GET /api/admin/storage/stats`, `/orphans` | P2 | totalFiles/referenced/orphaned/unlinked/dangling/staleTus |
| Storage cleanup | `POST /api/admin/storage/cleanup[-media|-tus]` | P2 | dryRun ; tus filesystem-only |
| Instance update-status | `GET /api/admin/instance/update-status` | P2 | read-only ; GitHub latest release, 6h cache, pas de poller background, pas d'endpoint d'update (sécurité docker.sock) |
| Telemetry | `GET/PUT /api/admin/telemetry`, `/preview` | P2 | opt-in daily report « Say hi to Jannis » ; id UUID minté à la 1ʳᵉ activation |
| User list | `GET /api/admin/users` q/page/pageSize/showDeleted/homeInstance/role/joinedAfter/Before/sort | P1 | AdminUser[] |
| User instances | `GET /api/admin/users/instances` | P2 | distinct homeInstance |
| Promote/demote admin | `PATCH /api/admin/users/:id/role` | P1 | pas de fédération promotable ; pas de demote du dernier admin ; space_access_changed |
| Reset password | `POST /api/admin/users/:id/reset-password` | P1 | temp password 12 bytes base64url shown once ; passwordChangedAt invalide JWT ; force-disconnect |
| Delete user | `DELETE /api/admin/users/:id` | P1 | tombstoneUser ; pas de self-delete ; pas d'owner de spaces (409 ownedSpaces) |
| Peering approvals | `GET /api/federation/approval-requests`, `POST :id/approve|deny` | P2 | inbound+outbound ; autoAcceptPeering=false |
| Invite links CRUD | `GET /api/admin/invites`, POST/PATCH/DELETE | P1 | token/status dérivé (active/expired/exhausted/revoked) ; maxUses/expiresAt ; redemptions ; outlive creator |
| Federation peers mgmt | peers, recheck, revoke, reset, reset-events/acknowledge | P2 | status badges ; reset-detected banner ; detached-accounts card |
| Client settingsStore | streamingLimits/instanceSettings/isAdmin | P1 | null = unknown (pas de default inventé) |

**AMBIGU** : l'endpoint d'update d'instance est volontairement absent (sécurité : monter docker.sock = root hôte) ; `./update.sh` est le chemin officiel. Le telemetry est opt-in et respectueux (id conservé, askDue snooze 7j).

## 13. Fédération — P1 (détail dans protocol-auth.md + federation.md)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| S2S HMAC auth | `authenticateS2SPeer` (headers, signature, nonce) | P1 | côté serveur ; client origin-aware |
| Peer handshake | `peerHandshake.ts` (503 l.) | P1 | establishment S2S |
| Relay | `relay.ts` (344 l.) | P1 | relay événements/messages |
| Sync page | `syncPage.ts` (520 l.) | P2 | |
| Approvals | `approvals.ts` (688 l.) | P2 | peering approvals |
| Attach (ré-attach) | `attach.ts` (318 l.) + attach-proof | P2 | |
| Lookup | `lookup.ts` (151 l.) | P2 | |
| Epoch guard | `fetchPeerEpoch` | P1 | protection incarnation reset |
| Client multi-instance | `instanceStore`/`federationStore` + `getApiForOrigin` | P1 | fan-out explore/directory, LWW layout |

## 14. Uploads / fichiers — P0 (détail dans protocol-auth.md + uploads.md)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Upload resumable (tus) | `@tus/server` + `@tus/file-store`, `/api/files` | P0 | auth inline Bearer, ownership guard, rate 30/min |
| Service fichiers | `GET /api/uploads/:filename` | P0 | |
| Attachments messages | cascade FK | P0 | |
| Client tus Rust | à porter (pas de SDK officiel) | P0 | reqwest + protocole tus |

## 15. Présence & activité — P1 (activity-presence.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Statut choisi | `users.chosen_status` (online/idle/dnd) | P0 | jamais offline ; survit disconnects ; REST PATCH + WS presence_update |
| Statut live | `users.status` (online/idle/dnd/offline) | P0 | fixé par WS auth (pas login REST) ; boot reset stale rows |
| connect/disconnect | statusOnConnect / finalizeDisconnect (5s grace) | P0 | broadcast profile audience + S2S relay |
| Replica presence | `ws/replicaPresence.ts` (projection mémoire) | P1 | ligne répliquée montre présence home ; memory-only |
| selfStatus | session vs trueHome owner | P1 | statusAuthority ; trueHomeStatus localStorage 24h |
| Activity (ephemeral) | WS `activity_update`, ConnectionManager.userActivities | P2 | jamais persisté DB ; rate 3s serveur, debounce 5s client |
| Activity types | custom/playing/listening/watching/streaming | P2 | ACTIVITY_PRIORITY ; max 5/user ; getPrimaryActivity |
| Activity validation | validateActivities (ws/presenceEvent.ts) | P2 | name/details/state ≤128, url ≤512, timestamps cap ~2100 |
| showActivity toggle | REST PATCH /api/users/@me + cache | P1 | off → clear activities + presence_update [] |
| Ready snapshot | userActivities + userActivityIdentities | P1 | space/DM members + friends ; synthetic custom from customStatus |
| Friendship snapshot | exchangeFriendPresence à la création d'amitié | P2 | best effort, jamais échoue l'amitié |
| Desktop detection | activityDetector 15s poll + IPC | P2 | boundary desktop.md ; process scanning, game dictionary |
| Broadcast scope | collectProfileBroadcastTargetIds (co-members+friends) | P1 | jamais soi-même ; une send par user id |

**AMBIGU** : les activités sont desktop-only (process scanner) ; le client Rust natif pourra faire la détection d'activité native (process list) — à planifier. Le statut DND gate les alertes (sounds.md). Le replica presence est subtil (projection mémoire, boot reset).

## 16. Localisation — P1 (détail dans localization.md, à enrichir)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| i18n de/en/pt/ru/zh | i18next (web) → fluent/i18n-embed (Rust) | P1 | |
| Mapping ErrorCode → messages | `i18n/errors.ts`, describeErrorCode | P0 | clés pour UX erreurs |

## 17. Layout / dossiers sidebar — P1

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Space layout + folders | `PUT /api/users/@me/space-layout` | P1 | LWW, multi-instance push, `new:*` folder IDs |
| Multi-tab sync | WS `space_layout_updated` | P1 | |

## 18. Directory / Outer Space — P2 (détail dans directory.md, à enrichir)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Directory spaces | `GET /api/directory/spaces`, `GET /api/directory` | P2 | hub externe, directoryEnabled |
| Connect-then-join | (client) directoryStore | P2 | |

## 19. Explore / découverte — P1

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Explore spaces | `GET /api/spaces/explore` | P1 | discoveryEnabled, multi-instance fan-out |
| Join request workflow | (voir §3) | P1 | |

## 20. Mobile / responsive — P2 (détail dans mobile-ui.md, à enrichir)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| UI mobile (uiStore.isMobile) | (client web) | P2 | client natif Rust = UI propre, pas de mobile web |

## 21. Project Hub — P2 (détail dans project-hub.md, à enrichir)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Project hub | `projectHubStore` | P2 | fonctionnalité niche |

## 22. Telemetry / metrics — P2 (détail dans telemetry.md, metrics.md)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Telemetry opt-in | telemetry.ts, adminTelemetry.ts | P2 | opt-in, respect vie privée |
| Metrics | metrics.ts | P2 | |

## 23. Embeds / liens — P1 (détail dans embeds.md, à enrichir)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Embeds de liens | WS `embeds_resolved`, embeds.md | P1 | |

## 24. Sounds / notifications — P1 (sounds.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Cues audio (Ogg Vorbis) | 14 fichiers `public/sounds/` | P1 | self-authored ; AudioManager gain envelope anti-pop |
| Message alert rule | `messageAlertsUser`/`isMessageAlert` | P0 | jamais soi-même ; DM always ; canal suit policy |
| Notification policy | `resolveChannelNotificationPolicy` (shared) | P0 | all/mentions/nothing + mute (off/1h/8h/24h/until lifted) |
| suppressEveryone/suppressRoles | space-wide switches | P1 | channel hérite, ne peut pas set |
| Mass mention stamp | mentionEveryone/mentionRoleIds (serveur) | P1 | jamais depuis le texte ; instance pré-permission = pas d'alert |
| DND gate | `isAlertAllowed(kind, selfStatus)` | P0 | dnd withhold message+incoming_call ; badges continuent |
| Notification settings REST | `routes/notificationSettings.ts` + WS `notification_settings_updated` | P1 | keyed by user row on space's instance ; origin routing |
| voice cues | mute/deafen/camera/join/leave/disconnect/stream | P1 | effectiveMuted/Deafened ; LK-connect-boundary rule |
| DM call cues | call_ringing (loop)/call_calling | P1 | DND withhold ringing+OS notif ; card reste |
| Stream watch cues | stream_user_joined/left | P2 | data-channel ping streamWatchProtocol ; identity-keyed |
| Desktop notifications | window.backspace.showNotification | P1 | renderer gate avant IPC ; badge set-badge-count |

**AMBIGU** : les sons sont self-authored (pas d'audio tiers) ; le client Rust doit porter AudioManager (cpal/rodio) + les fichiers Ogg. Pas de sons pour DM call accepted/missed, friend request, move-to-channel (out of scope).

## 25. Message list — P0 (message-list.md lu intégralement)

| Fonctionnalité | Contrat | Priorité | Notes |
|---|---|---|---|
| Rendu stream messages | MessageList.tsx (1446 l.) | P0 | anchor model (bottom/message), scrollAnchor.ts |
| Pagination backward | `GET /api/channels/:id/messages` before/after/limit | P0 | slot constant-height PAGINATION_SLOT_HEIGHT_PX anti layout-shift |
| Forward paging (detached windows) | `after` cursor, X-Backspace-Paging | P1 | loadNewerMessages ; origin sans forward paging = return to present |
| Open at first unread | readStates snapshot, UnreadDivider 64px | P0 | firstUnreadMessageId ; loadMessagesAround si page ne l'atteint pas |
| Mark read | ackChannel 200ms après anchor bottom | P0 | read positions forward-only ; detached ne marque pas |
| Jump-to-message | search/reply preview → jumpToMessage(id) | P1 | loadMessagesAround, smooth scroll, highlight 2s |
| Jump to Present | bottom anchor + reload newest page | P1 | detached windows |
| Position memory | scrollPositions Map, session-only | P1 | evicted avec MAX_CACHED_CHANNELS |
| Composer clearance | --composer-clearance CSS var (ResizeObserver) | P0 | issue #361 : jamais retirer la var |
| Embed dimension reservation | reserve width/height si connus | P1 | Anti letterbox (revert 0c84029) ; VideoEmbed 16:9 fixe |
| Reconnect ready | clear cache + force-reload open channel (1er ready) | P0 | refresh ready (instances ≤1.7.0) ne reload pas |
| Smooth-scroll intent | smoothScrollIntentRef bottom/message, deadline 800ms | P1 | scrollend final pin |
| loadStates | waiting/loading/failed per channel | P1 | LoadFailedNotice overlay, Try again |
| in-flight dedup | Map<channelId,Promise> loadMessages/loadMoreMessages | P1 | fix pagination skeleton federated |

**AMBIGU** : le modèle d'anchoring est très détaillé (scrollAnchor.ts) ; le client Rust (Iced) aura un modèle de scroll différent — l'ancrage par id+offset est portable, mais le `scrollIntoView`/ResizeObserver web n'a pas d'équivalent direct. À adapter.

---

## Synthèse priorités V1 (proposition)

**P0 (cœur V1)** : auth/JWT/session, spaces CRUD, invites/join, channels/categories, permissions/rôles, membership, messages (envoi/édit/delete/réactions/read states), DM (1-1 + groupe + transferts), uploads tus, layout, i18n + ErrorCode mapping, message list (pagination/ancrage/mark-read).

**P1 (V1 importante)** : voice/vidéo LiveKit, social/amis, search (canal/DM/around), admin (settings/users/invites), fédération (S2S + multi-instance), présence/statut, sounds/notifications, explore, embeds.

**P2 (V2+)** : partage d'écran, directory/Outer Space, project hub, telemetry/metrics, mobile web (N/A natif), owner title, attach-proof, activities (détection desktop).

## État de couverture des docs

**Lus intégralement et enrichis (10)** : spaces.md, permissions.md, dm-system.md, voice.md, social.md, admin.md, search.md, message-list.md, sounds.md, activity-presence.md.
**Couverts par les analyses protocole** : api.md (→protocol-rest.md), auth.md (→protocol-auth.md), websocket.md (→protocol-ws.md), uploads.md (→protocol-auth.md), federation.md (→protocol-auth.md).
**À enrichir (groundés via stores web + analyses, lecture intégrale pas faite)** : directory.md, embeds.md, localization.md, mobile-ui.md, project-hub.md, client-federation.md, database.md, deployment.md, design-system.md, metrics.md, telemetry.md, security-scanning.md, web-security.md.

**AMBIGU** : les sections « à enrichir » reposent sur les analyses protocole + stores web ; leurs contrats réseau sont cohérents avec les 159 routes REST et les événements WS déjà inventoriés, mais les détails fonctionnels fins (embeds, directory, localization, mobile-ui, project-hub) ne sont pas repris ici.

VERDICT: PARTIAL — cœur V1 complet et 10 docs enrichis en profondeur ; ~13 docs restants grounded via analyses protocole, lecture intégrale à faire pour affiner embeds/directory/localization/mobile-ui/project-hub/client-federation.