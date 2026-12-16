# Matrice de parité — LOT A2 (7 docs)

Source : /home/ai/projects/backspace-upstream @ c3290e3c8c1077dbaefc71d215113406096eaafe, lecture seule.

Contexte : Backspace Client RS est un client natif Rust (Iced/Tokio, cf. rust-stack.md), pas Electron. Les fonctionnalités purement Electron (IPC, fuses, webPreferences, tray, deep links Electron) sont donc hors-scope par nature ; seules leurs équivalles fonctionnelles (auto-update, keybinds globaux, notifications natives) comptent.

## Sous-lot 1 : desktop.md, desktop-security.md, directory.md

### desktop.md (docs/systems/desktop.md, 1523 lignes)

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client (haute/moyenne/basse/hors-scope) | Notes |
|---|---|---|---|---|
| Fenêtre principale (taille, état persisté, close→tray) | `packages/desktop/src/main.ts` (createWindow) | aucun | hors-scope (natif) / équivalent fenêtre Iced | Fenêtre Iced native à créer ; persistance état fenêtre à prévoir (fichier userData). |
| Instance picker (URL d'instance sauvegardée, changement non destructif) | `main.ts`, `instanceUrl.ts`, `resources/instance-picker.html` | lecture URL instance au démarrage | haute | Le client RS doit gérer sélection/changement d'instance ; sauvegarde locale de l'URL (config/keyring). Équivalent direct du flux BACKSPACE_URL → instance-url.json. |
| Auto-launch / démarrage minimized | `main.ts`, `autoLaunch.ts` | aucun | basse | OS-specific (login items). Non critique V1 ; équivalent via crates OS. |
| Tray icon + menu contextuel | `main.ts` (loadTrayIcon) | aucun | moyenne | Équivalent natif : tray Iced immature ; reporter V1+, minimiser/fermer en tray. |
| Deep linking `backspace://` | `main.ts`, `deepLink.ts` | aucun protocole direct | moyenne | Protocol registration natif à faire ; sert les invites/federation. V2. |
| Interception `/join/` intra-instance | `main.ts:391`, `set-connected-origins` | routage interne (pas REST) | basse | Spécifique Electron (setWindowOpenHandler) ; en natif, gérer les liens `/join/` dans le navigateur interne ou ouvrir externe. |
| Auto-update (electron-updater, capability auto/manual, GitHub Releases) | `updateCapability.ts`, `updateStatus.ts`, `updateDismissal.ts`, `updaterCache.ts` | feed GitHub Releases (HTTPS, latest*.yml) | moyenne | cf. rust-stack.md §8 : cargo-dist + updater maison (signatures). Le pattern « mesurer plutôt que supposer » est à reprendre. V1 : au minimum vérifier la version et pointer vers les releases. |
| Notifications natives (rétention, badge, clic→chat) | `main.ts` (showNotification), `notificationRetention.ts` | aucun | haute | Forte valeur pour un client de chat. Retention (anti-GC) est un piège Electron ; en natif, simpler. Clic doit naviguer vers `/channels/<spaceId>/<channelId>`. |
| Menu applicatif (macOS/Windows/Linux) | `main.ts` | aucun | basse | Menu natif Iced possible ; non bloquant V1. |
| Screen share (getDisplayMedia, preselection, Wayland picker, system audio PipeWire) | `main.ts`, `systemAudio.ts`, `systemAudioCapability.ts`, `screenSharePolicy.ts` | aucun (capture OS) | haute (voix/écran) mais lourd | cf. rust-stack.md §6 : capture via xcap ou portail Wayland. La politique de confiance (focus + cache 1s) est un bon modèle. Dépend du crate media. |
| Cache clearing au démarrage | `main.ts` | aucun | hors-scope | Spécifique Electron (service workers). Pas d'équivalent nécessaire. |
| IPC registry (30+ canaux fire/handle) | `main.ts:registerIpcHandlers`, `preload.ts` | aucun | hors-scope | Architecture Electron ; le client RS communique en interne (events Iced), pas de pont IPC. |
| API preload `window.backspace` | `preload.ts`, `electron.d.ts` | aucun | hors-scope | Idem. |
| Activity detection (jeux, polling 15s, dictionnaire GitHub) | `activityDetector.ts`, `resources/games.json` | fetch HTTPS GitHub raw (ETag, 304) | basse | RPC-style activity presence. Nécessite listing processus OS (sysinfo crate) + dictionnaire. V2+. |
| Keybinds globaux (uIOhook, Wayland portal GlobalShortcuts) | `keybindManager.ts`, `globalShortcutsPortal.ts`, `keybindStore.ts` | aucun | haute (voix : PTT/mute) | Actions bindables : toggleMute, toggleDeafen, pushToTalk, toggleCamera, toggleScreenShare, disconnect. Hash djb2 des `KeyboardEvent.code` — à reproduire exactement pour la compatibilité des configs stockées (« backspace-keybinds »). Wayland : portail D-Bus org.freedesktop.portal.GlobalShortcuts. |
| PTT / dispatch des actions | `useKeybinds.ts` (web) | aucun | haute (liée voix) | Ne dispatche que si l'utilisateur est dans un canal vocal ; respecte l'enforcement mute/deafen du space. |
| Build/signature (afterPack, macSign ad-hoc, fuses) | `scripts/afterPack.js`, `scripts/macSign.js`, `electron-builder.yml` | aucun | hors-scope (Electron) | cf. rust-stack.md §8 : cargo-dist bundlers ; signature Developer ID/Authenticode recommandée pour l'updater. |
| Flatpak (manifest, sandbox, updates external) | `flatpak/`, `io.github.TheZwiss.backspace.yml` | aucun | basse | Packaging Linux optionnel V2. Capability « external » = le gestionnaire de paquets possède les updates. |
| Fichiers userData persistés (instance-url, window-state, auto-launch, update-state, games-cache) | `main.ts`, `userDataMigration.ts` | aucun | haute (subset) | Répertorier les fichiers de config du client RS ; migration `@backspace/desktop` → `Backspace` si on réutilise les chemins. |

### desktop-security.md (docs/systems/desktop-security.md, 165 lignes)

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés | Priorité V1 client | Notes |
|---|---|---|---|---|
| webPreferences durcies (contextIsolation, sandbox, nodeIntegration:false) | `main.ts:createWindow` | aucun | hors-scope | Rendu = code distant non fiable ; en natif, le « renderer » est notre propre code — la menace diffère. |
| Fuses Electron (RunAsNode, CLI inspect, OnlyLoadAppFromAsar) | `scripts/afterPack.js`, `@electron/fuses` | aucun | hors-scope | Spécifique Electron. En natif : équivalent = binaire signé, pas de REPL embarqué. |
| Asar integrity validation (non activée, gated Developer ID) | doc §« Asar integrity » | aucun | hors-scope | Non pertinent natif ; la leçon (fail-closed sans signature vérifiable) s'applique à notre updater. |
| will-navigate deny handler (allowlist : même origine, picker file://, pairs federation connus) | `navigationPolicy.ts`, `main.ts` | aucun | hors-scope (Electron) mais principe utile | Principe : limiter la navigation top-level aux origines de confiance. En natif : pas de navigation web, N/A. |
| Énumération screen-sources gardée (sender guard, focus, cache 1s) | `screenSharePolicy.ts`, `main.ts` | aucun | haute (si capture écran V1) | Bounder la collecte silencieuse par un client web hostile ; à reproduire dans le crate media : capture uniquement sur demande explicite. |
| Developer ID / notarization / Authenticode (non faits, steps documentés) | doc §« Developer ID signing » | aucun | moyenne (updater/signage) | Gap connu upstream. Pour le client RS : signer les releases (cf. rust-stack.md §8) est nécessaire pour un updater fiable. |
| Auto-update non vérifié (Windows/Linux unsigned, macOS ad-hoc impossible) | doc §« Known gap » | feed GitHub HTTPS | moyenne | Renforce la priorité « updater signé » côté RS. |
| Sections « Not verified » (fuses non vérifiés hors macOS arm64, will-navigate jamais testé en build packagé) | doc §« Not verified » | aucun | hors-scope | Note de prudence : ne pas surestimer la couverture des tests upstream. |

### directory.md (docs/systems/directory.md, 1460 lignes)

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client | Notes |
|---|---|---|---|---|
| Document « Outer Space » servi par l'instance | `routes/directory.ts` (GET /api/directory/spaces) | `GET /api/directory/spaces` (public, non authentifié, cache 30s, no-cache) | haute (côté client : consommation) | C'est le endpoint serveur lu par le hub ; le client RS le consomme via le proxy. Schéma `schema:1`, ≤200 spaces, ordre memberCount puis createdAt. |
| Feed proxy côté client | `routes/directory.ts` (GET /api/directory) | `GET /api/directory?q=&limit=&offset=` (authentifié, 404 directory_disabled, 502 directory_unreachable, rate-limit 30/min/adresse) | haute | Le navigateur ne parle jamais au hub directement ; toujours via l'instance. limit 1–100 (défaut 50), offset ≤1000, cache 60s côté proxy, pagination « Show more ». |
| Ping instance → hub | `directory/pinger.ts` | `POST {DIRECTORY_ENDPOINT}/v1/ping` body `{schema:1, origin}` | hors-scope (côté serveur) | Pinger serveur ; le client RS n'émet pas de pings. Backoff 1/5/15/60 min, Retry-After, 410 = hub retiré. |
| Hub (Cloudflare Worker explore.backspacechat.com) | `scripts/directory-hub/` | `POST /v1/ping`, `GET /v1/spaces` (public, edge cache 60s) | hors-scope (infrastructure) | Le client RS ignore le hub ; il lit `/api/directory` de son instance. |
| Opt-in listing : ladder admin (invite/local/global) | `routes/settings.ts` (applyDiscoveryAndDirectory), `GeneralPanel.tsx` | `GET /api/settings/instance`, `PATCH /api/settings/instance` (directoryEnabled, discoveryEnabled, directoryBrowseEnabled) | haute (UI admin) | Erreurs : 400 directory_requires_discovery, field_not_boolean. Invariant : discovery off ⇒ directory off. UI : radiogroup 3 rungs + switch browsing + statut pings (directoryLastPingAt/directoryLastError), relecture 10s. |
| Opt-in listing par space | `routes/spaces.ts` (directoryListed), `SpaceSettings.tsx:DiscoveryPanel` | `PATCH /api/spaces/:id` (directoryListed) | haute (UI space) | 400 directory_private_space si privé ; drapeau effacé si visibility devient private. MANAGE_SPACE requis. |
| Flags publics instance info | `routes/instance.ts` | `GET /api/instance/info` (directoryConfigured, directoryAvailable, directoryEnabled) | haute | La section Outer Space est gate sur `directoryAvailable` lu une fois au mount. `directoryBrowseEnabled` n'est pas lisible par un member (admin-only) ; on déduit de la paire configured/available. |
| Explore page : Inner + Outer Space, dédoublonnage par origine | `ExplorePage.tsx`, `OuterSpaceSection.tsx`, `directoryStore.ts`, `utils/directory.ts` | `GET /api/directory`, `exploreStore.fetchSpaces()`, WS ready (streamingLimits) | haute | Inner toujours au-dessus ; dédoublonnage par origine canonique (connected/connecting en interne) ; pagination (origin,id) ; ignore les réponses de requêtes plus anciennes. |
| Connect-and-join depuis une carte Outer | `ConnectAndJoinModal.tsx`, `directoryStore.connectAndJoin/loginAndJoin`, `instanceStore.connectToInstance` | probeInstance, connectToRemote (mot de passe vérifié contre l'instance home), publicJoin/requestJoin | haute | Flux federation : resume token si possible, sinon login + `loginToRemote`, 409 already_member = succès. `needs-remote-password` → phase fallback. |
| ConnectionChips (connexions auth_expired/unreachable) | `ConnectionChips` dans ExplorePage | reconnectInstance, reauthenticateInstance, loginToRemote | moyenne | Chips sous Inner Space ; ReauthForm partagé avec le panneau Connections. |
| InstanceDiscoveryHint (raisons + actions admin) | `InstanceDiscoveryHint.tsx`, `DirectoryConfirmations.tsx` | GET /api/instance/info, PATCH settings (discoveryEnabled/directoryEnabled/directoryBrowseEnabled) | moyenne | Lignes dérivées (jamais premier match), ConfirmDialog avant listing/browsing, « List them » écrit le couple {discoveryEnabled:true, directoryEnabled:true}. |
| Erreurs directory_* | `packages/shared/src/errors.ts` | directory_disabled, directory_unreachable, directory_private_space, directory_requires_discovery | haute (mapping erreurs) | 4 codes enregistrés, décrits dans errors.json ; le client RS doit les mapper (i18n cf. localization). |
| WS ready : directoryListed sur Space | `packages/shared/src/types.ts` | WS `ready` payload (Space.directoryListed) | haute | Le champ directoryListed voyage partout où un Space est sérialisé (spaces routes, explore, WS ready). |
| Env DIRECTORY_ENDPOINT | `packages/server/src/config` | — | hors-scope (config serveur) | Vide = feature désactivée ; défaut https://explore.backspacechat.com. |
| Dépendance i18n (4 langues en/de/ru/zh) | catalogues `spaces.*`, `admin.*`, `errors.json` | — | haute (avec localization.md) | Voir section localization.md ci-dessous. |

### Notes du sous-lot 1

- desktop.md/desktop-security.md : la quasi-totalité est Electron-spécifique → hors-scope pour un client natif Rust. Les éléments transposables : instance picker, notifications natives, keybinds globaux (dont le hash djb2 à reproduire pour la compatibilité), screen share avec politiques de confiance, updater capable/signé.
- directory.md : entièrement pertinent côté client — c'est une fonctionnalité Explore/federation avec des contrats REST clairs. Le client RS doit implémenter : lecture `/api/directory`, UI Outer Space, connect-and-join, UI admin/space settings directory, mapping des 4 erreurs.
- AMBIG : le doc ne précise pas si un client tiers (non-web) peut lire le feed ; les contrats sont génériques REST, donc oui par construction. Rien d'inventé.

## Sous-lot 2 : dm-system.md, embeds.md

### dm-system.md (docs/systems/dm-system.md, 1083 lignes)

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client | Notes |
|---|---|---|---|---|
| Liste des DM | `dmChannelWire.ts:loadOpenDmChannels` | `GET /api/dm` (JWT) + payload WS `ready.dmChannels` | haute | Exclut closed=1 et supprimés ; tri par lastMessage.createdAt desc ; même contenu que le ready. Champs requis : id, federatedId, ownerId, ownerHomeUserId/Instance, name, icon, metadataUpdatedAt, members, lastMessage (avec `type`). |
| Création DM 1-sur-1 | `dm.ts` (POST /api/dm), `dmConversation.ts:findOrCreateOneOnOne` | `POST /api/dm` body `{userId}` ou `{homeUserId, homeInstance}` | haute | 201 si créé, 200 si existant ; pas d'événement federation à la création ; client route vers l'instance home ; routing ultérieur via getChannelOrigin → getApiForOrigin ; failover sibling si origine perdue (cf. client-federation). |
| Création DM groupe | `dm.ts` (POST /api/dm/group) | `POST /api/dm/group` (CreateGroupDmRequest : users ≥2, ≤10 au total, fromDmChannelId pour upgrade 1-sur-1) | haute | Amitié requise (lecture table friends de CETTE instance → envoyer au home du user) ; ownerId jamais NULL pour un groupe. |
| Fermeture soft / réouverture auto | `dm.ts` (DELETE /api/dm/:id), `reopenForClosedMembers` | `DELETE /api/dm/:id` ; WS `dm_channel_closed`, `dm_channel_created` (reopen) | haute | closed=1 sur dm_members ; réouverture auto au premier message ou début d'appel ; état closed last-writer-wins via closed_changed_at. |
| Ajout de membre groupe | `dm.ts` (POST /api/dm/:id/members), `AddDmMemberModal.tsx` | `POST /api/dm/:id/members` body `{userId}` ou `{homeUserId, homeInstance}` | haute | Requêtes vers getFriendsHomeOrigin() (home vrai pour compte fédération) ; upgrade 1-sur-1 → groupe via fromDmChannelId. |
| Kick (owner-only) | `dm.ts` (DELETE /api/dm/:id/members/:targetUserId), `groupDmOwnerActions.ts` | `DELETE /api/dm/:id/members/:targetUserId?homeInstance=` | moyenne | Federated : query homeInstance ; routage vers getOwnerInstanceForDm (pas getChannelOrigin) ; OwnerInstanceUnavailableError si instance owner non connectée. |
| Transfert de propriété | `dm.ts` (POST /api/dm/:id/transfer) | `POST /api/dm/:id/transfer` body `{newOwnerId}` ou `{homeUserId, homeInstance}` | moyenne | Args fédération prioritaires sur newOwnerId ; auto-transfert au départ du owner (remainingMembers[0]). |
| Quitter un DM groupe | `dm.ts` (DELETE /api/dm/:id/members) | `DELETE /api/dm/:id/members` | haute | 400 si 1-sur-1 (utiliser close) ; sortie d'appel vocal d'abord ; dernier membre → soft-delete + GC 24h. |
| Métadonnées groupe (name/icon) | `dm.ts` (PATCH /api/dm/:id) | `PATCH /api/dm/:id` body `{name?, icon?}` ; WS `dm_channel_updated` | moyenne | Owner-only, 400 sur 1-sur-1, 403 non-owner ; icon : filename upload ou URL absolue ; metadataUpdatedAt = version vector serveur (jamais dans le WS payload) ; messages système name_changed/icon_changed. |
| Messages DM (send/edit/delete) | `dm.ts`, `dmMessageRules.ts` | `POST /api/dm/:id/messages` (rate limit 5/5s, 429 rate_limited), `PATCH /api/dm/messages/:id`, `DELETE /api/dm/messages/:id` ; WS `dm_message_create/edit/delete`, `dm_message_created/updated/deleted` | haute | Content ≤4000 chars (content_too_long), attachments ownership, replyToId même canal (reply_target_invalid) ; auteur-only edit/delete ; WS applique le même rate limit par adresse socket. |
| Pagination messages | `dm.ts` | `GET /api/dm/:id/messages?before=&limit=` (limit 1-100 défaut 50, ordre chronologique oldest-first) | haute | Curseur = message id. |
| Tombstone « Deleted User » | `userDeletion.ts`, `permissions.ts:isDeadOneOnOne`, `DmDeletedNotice.tsx` | 403 `recipient_deleted` (REST) / error `recipient_deleted` (WS) sur create/edit/delete/réactions | haute | 1-sur-1 conservé en lecture seule (partner 'Deleted User' via sanitizeUser) ; groupe perd le membre ; client : retirer affordances add-reaction, composer → notice DmDeletedNotice (isDeletedPartnerDm) ; user_updated live flip. |
| Messages système DM | `dmSystemEvents.ts`, `dmSystemMessages.ts`, `SystemMessage.tsx`, `dmFormatters.ts` | contenu JSON typé ; seul `space_invite` est relayé comme message | haute | parseDmSystemEvent obligatoire (jamais lire content brut) ; événements : member_added/removed, owner_changed, name_changed, icon_changed, space_invite ; system_message_immutable ; previews sidebar via formatDmSidebarPreview (type 'user'|'system' requis sur lastMessage). |
| Invite d'espace par DM | `POST /api/dm/space-invite` (spaces.md) | `POST /api/dm/space-invite` ; snapshot + inviteCode 8-hex ; client : invitePreview + joinByCode | moyenne | spaceInstanceOrigin = home de l'espace (pas l'expéditeur) ; « Ask to join » si request. |
| Fusion client des conversations (ADR 0002) | `dmConversations.ts` (upsertCopy, mergeOriginListing), `spaceStore.ts` | WS events dm_channel_created/closed/updated, dm_member_added/removed, dm_owner_updated | haute | Seule entrée d'une copie de conversation côté client ; dmChannels dérivé ; userViews cache home-wins ; reloadDmsForOrigin pour pairs ≤1.6.1. |
| Owner-only routing | `groupDmOwnerActions.ts` (getOwnerInstanceForDm) | requêtes vers ownerHomeInstance | haute | Diverge de getChannelOrigin après transfert manuel ; non-owner ops restent via getChannelOrigin. |
| Origine normalisée | `dm.ts`/federation | homeInstance domaine nu vs URL complète | haute (pitfall) | Toujours normaliser avant comparaison ; échec = événements silencieusement perdus. |
| Relay federation DM (côté serveur) | `federationOutbox.ts`, `routes/federation.ts` | outbox events : create/update/delete/member_add/remove/ownership_transfer/dm_close/dm_reopen/read_state_update/reactions | hors-scope (serveur) mais contrats à connaître | Le client RS ne fait pas de relay ; il consomme les résultats WS. FederationMessageRef {messageId, messageHomeInstance} pour nommer un message inter-instance ; mentions réécrites avec ids locaux. |

### embeds.md (docs/systems/embeds.md, 516 lignes)

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client | Notes |
|---|---|---|---|---|
| Pipeline embeds (extraction, classification, résolution) | `embedResolver.ts`, `embedClassifier.ts` | fetch HTTP sortants (BackspaceBot/1.0, SSRF-guardés) — côté serveur | hors-scope (serveur) | Le client RS reçoit des Embed déjà résolus ; max 5 URLs/message, regex https?://. |
| Types Embed | `packages/shared/src/types.ts` (Embed, EmbedType, EmbedProvider) | — | haute (modèle de données) | EmbedType: generic/video/image/audio/rich ; Provider: youtube/vimeo/spotify ; champs id, messageId/dmMessageId, url, embedType, provider, title, description, image, embedUrl, width, height, color (toujours null), createdAt. |
| Événements WS embeds | `embedResolver.ts`, `useWebSocket.ts` | WS `embeds_resolved` (channels : messageId, channelId, embeds[]) et `dm_embeds_resolved` (messageId, dmChannelId, embeds[]) | haute | Patch du message dans le store ; contexte fédération : resolveAssetUrl(embed.image, origin) pour URLs relatives. |
| Ré-resolution à l'édition | `routes/messages.ts`, `routes/dm.ts`, `ws/events.ts` | `PATCH /api/messages/:id`, `PATCH /api/dm/messages/:id`, WS message_edit/dm_message_edit → broadcast avec embeds[] vides puis embeds_resolved | haute (comportement attendu) | Delete-then-resolve : edit immédiat avec embeds vidés, nouveaux embeds arrivent après via l'événement. |
| Chargement batch | `embedResolver.ts` | inclus dans les réponses de fetch d'historique messages (pas d'endpoint dédié mentionné) | haute | Map<messageId, embed[]> côté serveur. |
| Rendu client : EmbedRenderer + 5 types | `EmbedRenderer.tsx`, `GenericEmbed/ImageEmbed/RichEmbed/VideoEmbed` | iframes youtube-nocookie, player.vimeo, open.spotify (click-to-load) | haute (UI) | Video : thumbnail→iframe au clic (autoplay=1) ; Image : aspectRatio réservé si dims connues, lightbox ; Rich/Spotify : click-to-load, sandbox iframe, hauteur 152px ; Generic : null si pas de title, thumbnail 80x80 ; Audio : <audio> controls. |
| Contrat de réservation de dimensions | `embedResolver.ts` + renderers | — | haute (UI) | Serveur doit peupler width/height (OG ou probe 32KB) ; client doit réserver quand connues et JAMAIS de fallback aspect-ratio (sinon letterbox, cf. revert 0c84029). |
| Endpoint metadata | `metadataFetcher.ts` | `GET /api/utils/metadata?url=` (auth) | basse | Préview ad-hoc ; optionnel V1. |
| Protection SSRF | `ssrf.ts`, `ipClass.ts` | safeFetch avec re-validation par hop, ≤5 redirects, IP publiques seulement | hors-scope (serveur) mais pertinent si le client RS fetch des metadata | Si le client RS résout des embeds localement, répliquer la classification IP (fail-closed) — cf. crates ip-ranges / reqwest redirect policy. |

### Notes du sous-lot 2

- dm-system.md : cœur du client (DM 1-sur-1 et groupes) ; tous les endpoints REST + événements WS sont listés. Priorité haute quasi générale. Points de vigilance : routing origin-aware (getChannelOrigin vs getOwnerInstanceForDm), normalisation d'origine, invariant ownerId jamais NULL, messages système parsés uniquement via parseDmSystemEvent, tombstone lecture seule.
- AMBIG : le doc renvoie vers websocket.md et voice.md pour les formats wire détaillés des appels DM (dm_call_incoming, dm_call_undeliverable) — non analysés ici (hors lot A2).
- embeds.md : résolution côté serveur → hors-scope ; le client consomme des Embed résolus + 2 événements WS. Rendu = haute priorité UI.

## Sous-lot 3 — federation.md + localization.md

### federation.md (docs/systems/federation.md, 2303 lignes)

Doc serveur (fédération inter-instances S2S). La part *client* se réduit à : déclencher le peering, gérer les erreurs de pairage, consommer les WS de peering/présence/appels, et interpréter les identités fédérées. Le relay/outbox/HMAC est hors-scope.

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client | Notes |
|---|---|---|---|---|
| Peering S2S (handshake, auto-peering, peer/ensure) | `utils/peer.ts`, `utils/federation.ts`, `utils/peerOutbound.ts` | REST `POST /api/federation/peer/ensure` (JWT) ; handshake S2S `/peer/initiate`, `/peer/accept` (HMAC) | moyenne (UI admin pairage) | Handshake en 2 phases ; échange instanceName/instanceId (epoch) ; stockage/rotation des secrets. Le client RS appelle peer/ensure à l'ouverture de session ; le reste est serveur. |
| États de pair + `status_reason` | `utils/federationPeerState.ts` (seul writer des transitions) | WS `federation_peers_changed` (admins), `federation_peer_active` (tous les users en ligne) | moyenne | États : pending, active, unreachable, needs_attention, awaiting_approval, rejected, revoked. Le client affiche l'état ; les transitions sont poussées en WS. |
| File d'approbation de peering (`autoAcceptPeering=false`) | `utils/peerApproval.ts`, `utils/peerApprovalPolicy.ts` | REST `GET /api/federation/approval-requests`, `POST /api/federation/approval-requests/:id/approve`, `POST /api/federation/approval-requests/:id/deny` (JWT+admin) ; WS `federation_approval_request_received` (admins), `peering_subscription_changed` (user requérant), `peering_notification_received` (par subscriber) | moyenne (UI admin) | Création → 202 Accepted + approval token ; gate outbound (peer_approval_subscribers, peer_approval_notifications). Erreurs client : `peer_pending_local_admin` (409 add-ami), `peer_admin_required` (sendCallRelay), `peer_pending_approval`. |
| Gestion admin des pairs (reset / rotate / recheck / suppression définitive) | `routes/federation.ts`, `utils/federationReset.ts`, `utils/federationEpoch.ts` | REST `/api/federation/peers*` — **AMBIGU** : chemins exacts (GET/PATCH/DELETE `/peers/:id/reset`, `/rotate`, `/recheck`, `/permanent`) non revérifiés verbatim dans cette fenêtre | basse (admin) | Le doc documente une surface admin complète (section « admin ») ; à re-vérifier contre `routes/federation.ts` avant implémentation. |
| Détection de reset + `peer_reset_pending` | `utils/federationReset.ts`, `utils/federationRecovery.ts` | WS `federation_peer_reset_detected` (admins only, `{origin}`) ; 409 `peer_reset_pending` sur add-ami et création DM | haute (gestion erreurs client) | epoch = signal de détection uniquement ; `healResetIncarnation` au re-peering ; comptes détachés (federation_home_orphaned), `rehomeDetachedAccount`. |
| Comptes détachés / re-attach | `routes/home.ts`, `routes/auth.ts` | REST `POST /api/users/@me/reattach` (JWT), `POST /api/auth/attach-proof` (home) | haute | Le re-attach re-key le `federatedId` des DM 1-sur-1 (`reconcileDmChannelFederatedId`, cf. dm-system.md) ; erreurs `reattach_handle_taken`, `user_not_found`. |
| Suppression d'identité S2S | `routes/federation.ts` | REST `DELETE /api/federation/identity` (HMAC) | hors-scope (S2S) | Modes soft/full ; 409 `ownedSpaces`. |
| Lookup d'utilisateur S2S | `routes/federation.ts` | REST `POST /api/federation/users/lookup` (HMAC, 60/min) | hors-scope (S2S) | 404 `user_not_found` ; le flag discoverable n'est pas consulté. |
| Epoch / preuve d'attachement | `utils/federationEpoch.ts` | REST `POST /api/federation/epoch`, `POST /api/federation/verify-attach-proof` (HMAC, signé des deux côtés) | hors-scope (S2S) | epoch = identityId. |
| Outbox & pipeline de relay | `utils/federationOutbox.ts` | REST `POST /api/federation/relay` (inbound HMAC) ; headers `X-Federation-Signature` / `X-Federation-Timestamp` / `X-Federation-Nonce` | hors-scope (serveur) | `queueOutboxEvent`, `processOutboxTick`, backoff, buckets non-deliverable (call signaling), anti-rejeu. Le client RS ne fait pas de relay ; il consomme les résultats WS. |
| Profil sync (S2S) | relay event `profile_update` ; Home profile pull | REST `POST /api/federation/users/by-home-id` ; relay `profile_update` (username handle, displayName, avatar, banner, accentColor, avatarColor, bio, profileUpdatedAt) | basse | Règles de version `applyHomeProfile` ; garde detached ; `downloadProfileAsset` cap 8 MiB, `image/*` uniquement. |
| Presence sync | relay event `presence_update` (outbox-only) | WS `presence_update` (status online/idle/dnd/offline, activities, ts) | haute | Outbox-only (pas de mutation log) ; le receiver broadcast le WS ; le client affiche la présence des users distants. |
| Pull sync / initial sync | `utils/peerActivation.ts` | REST `POST /api/federation/sync` ; `startupBootstrapSync()`, `onPeerDeactivated` | hors-scope (serveur) | Rattrapage du mutation log ; recovery à l'activation de pair. |
| Appels DM inter-instances | `utils/dmCall.ts` | WS `dm_call_*` (`dm_call_incoming`, `dm_call_undeliverable {phase, terminal, failures}`) ; LiveKit room naming, token generation/scoping | moyenne | Direct delivery (pas d'outbox) ; raison `no_recipient` ; call registry in-memory ; détail de la machine à états dans voice.md (hors lot A2). |
| File replication (pièces jointes) | `federation_file_queue` | WS `federation_file_rejected` (toast ciblé) | basse | Cap de taille par pair ; migration tus = boundary. |
| Workers / janitor / settings cache | `utils/storageJanitor.ts` (`runFederationJanitor`) | — | hors-scope (serveur) | Cleanup périodique (24h grace) ; cache settings. |
| Helpers d'identité côté client | `identity.ts` (§16) | — | haute | `parseFederatedUsername` (user@instance) ; **AMBIGU** : liste verbatim des helpers non revérifiée dans cette fenêtre. |
| Migrations auto-réparatrices | `db/migrate.ts` (§17) | — | hors-scope (serveur) | Self-healing (group DM ownership, etc.). |

### localization.md (docs/systems/localization.md, 660 lignes)

Doc purement client : aucune surface REST/WS propre. Le seul contrat transverse est `ApiErrorBody`/`ErrorCode` (partagé avec le serveur). Priorité haute pour un client desktop RS (i18n, formatters, erreurs localisées, messages système traduits).

| Fonctionnalité | Système source (fichier) | Contrats réseau mentionnés (REST/WS) | Priorité V1 client | Notes |
|---|---|---|---|---|
| Bibliothèque i18n | i18next + react-i18next ; `loader.ts` | — | haute | Chargement par namespace à la demande (`import.meta.glob`, chunks Vite) ; fallback anglais bundlé. **AMBIGU** : liste verbatim des fichiers du header non revérifiée. |
| Langues & sélection | picker + persistance | — | haute | 5 langues : en, ru, de, pt-BR, zh. Détection : `localStorage['backspace-language']` → `navigator.languages` → en ; flag `released` ; picker avec nativeName ; persisté seulement au choix du picker ; **par-device** (pas par-compte) ; pose `document.documentElement.lang/dir`. |
| Namespaces & clés | catalogues JSON par namespace | — | haute | **AMBIGU** sur le compte exact (17 namespaces) non revérifié verbatim. Pluriels CLDR : `_one`/`_few`/`_many`/`_other` (+`_zero` optionnel) ; check script force les catégories + `t()` qui interpole `count`. |
| Dates / heures / nombres | `i18n/formatters.ts` ; hook `useFormatters` | — | haute | `formatTime`, `formatShort/Medium/Long/Full/NumericDate`, `formatDateTime`, `formatRelativeTime`, `formatRelativeDay`, `formatNumber`, `formatPercent`, `formatBytes`, `formatList`. APIs `Intl.*` ; locale = langue sélectionnée (pas `navigator`) ; jamais formatter en dur. |
| Erreurs serveur | `packages/shared` (union `ErrorCode` snake_case), `describeCodedError` | `ApiErrorBody {error, code?, statusCode, details?}` ; `sendError(reply, status, code, details?)` ; `HttpError.fromBody` parse code+details, unknown codes discarded | haute | Le serveur ne localise jamais. `describeError(err)` localise, interpole `details`, fallback anglais. Check script : chaque code a des mots dans chaque langue. |
| Messages système DM | clés `dm:system.*`, `parseDmSystemEvent`, `dmFormatters.ts` | — | haute | cf. dm-system.md (`SystemMessage.tsx`, `formatDmSidebarPreview`) ; contenu JSON structuré, jamais affiché brut ; formes `'timeline'`/`'preview'`. |
| Processus principal desktop | `l10n.ts` (catalogue main process), `language.json` | IPC `set-language` (relabel tray/menus) | haute (si client desktop RS) | 5 langues ; persistance `language.json` ; relabelisation tray/menus au changement de langue. |
| Cohérence des catalogues | check script (9 règles) ; sweep order | — | basse | Rattrapage documenté ; landing page `site/` exclue. |
| Ajouter une langue | procédure §Adding a language (4 étapes) | — | basse | Étapes : catalogue, check script, picker, IPC desktop. |

### Notes du sous-lot 3

- federation.md : doc serveur massif (2303 lignes). Part client = `peer/ensure` à l'ouverture de session, gestion des erreurs de pairage (`peer_reset_pending`, `peer_pending_local_admin`, `peer_admin_required`, `peer_pending_approval`, `PEER_EXISTS_RESET_REQUIRED`, `PEER_HANDSHAKE_IN_PROGRESS`, `PEERING_REQUIRES_APPROVAL`, `PEER_REVOKED`), UI admin (file d'approbation, gestion des pairs, reset-events), re-attach, identité fédérée (user@instance), et WS `federation_peer_*` / `peering_*` / `presence_update` / `dm_call_*`. Relay/outbox/HMAC/S2S = hors-scope.
- AMBIGU (federation.md) : chemins exacts des endpoints admin `/peers*` et liste verbatim des helpers d'identité (§16) non revérifiés dans cette fenêtre de contexte ; les événements WS, les endpoints S2S principaux et la file d'approbation sont groundés (grep + lecture des sections 401-634 et titres §10-§17). À re-vérifier contre les sources avant implémentation.
- localization.md : aucun endpoint REST/WS propre (doc client) ; le contrat transverse est `ApiErrorBody`/`ErrorCode`. Priorité haute pour un client desktop RS. AMBIGU sur le nombre exact de namespaces.
- Couverture du lot A2 : 7/7 docs traités — desktop.md, desktop-security.md, directory.md (sous-lot 1), dm-system.md, embeds.md (sous-lot 2), federation.md, localization.md (sous-lot 3).

VERDICT: COMPLETE