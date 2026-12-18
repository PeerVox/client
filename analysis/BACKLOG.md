# BACKLOG — Backlog fonctionnel Client Backspace RS

Dérivé de `analysis/feature-parity.md` (25 domaines, priorités P0/P1/P2).
Format : `[P] Fonctionnalité — contrat — crate cible — dépendances`.
Priorités : P0 cœur V1, P1 V1 importante, P2 V2+.

## P0 — Cœur V1 (indispensable)

### Gestion des fenêtres desktop (BLOQUANT V1 — spec `analysis/V1-WINDOW-CONTROLS.md`)
- [ ] F1 Fermer la fenêtre (commande `window_close` existe ; bouton UI manquant) — Claude + Codex
- [ ] F2 Réduire la fenêtre (commande `window_minimize` existe ; bouton UI manquant) — Claude + Codex
- [ ] F3 Maximiser/restaurer (commande `window_toggle_maximize` existe ; bouton UI manquant) — Claude + Codex
- [ ] F4 Déplacer depuis la barre de titre (`data-tauri-drag-region`) — Claude
- [ ] F5 Redimensionner sans décorations (commandes Rust étroites ou core:window restreint) — Codex
- [ ] F6 Double-clic titre → maximiser/restaurer — Claude
- [ ] F7 Plein écran (commande `window_fullscreen` + raccourci) — Codex + Claude
- [ ] F8 Mémorisation taille/position (config app ou plugin window-state) — Codex
- [ ] F9 Multi-écrans (clamp restauration sur moniteur courant) — Codex
- [ ] Conventions natives par OS (macOS traffic lights natifs, Windows/Linux custom) — Codex + Claude
- [ ] Mobile : navigation native Android/iOS, aucun contrôle desktop — Claude (M3)
- [ ] Permissions minimales (capability mise à jour, rien de générique) — Codex
- [ ] Validation réelle par plateforme (matrice §6 de la spec) — OpenCode, gate RC12

### Auth & session (crate: transport, core, secrets)
- [ ] Register local/fédéré (`POST /api/auth/register`) — transport
- [ ] Login (`POST /api/auth/login`) — transport
- [ ] JWT Bearer + gestion erreurs `code` — transport, protocol
- [ ] Stockage token keyring — secrets
- [ ] check-username / check-invite — transport
- [ ] Session / logout / reset stores — core

### Spaces (crate: core, transport)
- [ ] Créer space (`POST /api/spaces`) — transport
- [ ] Lister mes spaces (`GET /api/spaces`) — transport
- [ ] Détail space (`GET /api/spaces/:id`) — transport
- [ ] Modifier space (`PATCH /api/spaces/:id`) — transport
- [ ] Supprimer space (`DELETE /api/spaces/:id`) — transport
- [ ] Transférer propriété — transport
- [ ] Visibilités public/request/private — core

### Invites & join (crate: core, transport)
- [ ] Générer invite code (`POST /api/spaces/:id/invite`) — transport
- [ ] Join par code (`POST /api/spaces/join`) — transport
- [ ] Public join (`POST /api/spaces/:id/public-join`) — transport
- [ ] Join request (`POST /api/spaces/:id/request-join`) — transport
- [ ] Lister/décider join-requests — transport
- [ ] Invite preview (`GET /api/spaces/invite/:code/preview`) — transport
- [ ] Parser invite (code/URL/code@host) — core

### Channels & categories (crate: core, transport)
- [ ] Créer channel text/voice (`POST /api/spaces/:id/channels`) — transport
- [ ] Modifier channel (`PATCH /api/channels/:id`) — transport
- [ ] Supprimer channel (`DELETE /api/channels/:id`) — transport
- [ ] Catégories CRUD — transport
- [ ] Réordonner layout (`PATCH /api/spaces/:id/channel-layout`) — transport
- [ ] Overrides channel/category — transport

### Permissions & rôles (crate: core, protocol)
- [ ] Bits de permission (22 bits) — protocol
- [ ] Résolution computePermissions — core
- [ ] Hiérarchie rôles (canActOnMember/topRolePosition) — core
- [ ] Held-bits rule — core
- [ ] Créer/modifier/supprimer rôle — transport
- [ ] Assigner rôles à membre — transport
- [ ] Nickname membre — transport
- [ ] Client gating (roleHierarchy) — core
- [ ] Mass mentions (@everyone/@here/rôle) — protocol, core

### Membership (crate: core, transport)
- [ ] Leave / kick (`DELETE /api/spaces/:id/members/:uid`) — transport
- [ ] Ban / unban / lister bans — transport

### Messages espace (crate: core, transport, ui)
- [ ] Envoyer message (REST + WS `message_create`) — transport
- [ ] Éditer message — transport
- [ ] Supprimer message — transport
- [ ] Réactions (`reaction_add/remove`) — transport
- [ ] Typing (`typing_start`) — transport
- [ ] Channel poke — transport
- [ ] Read states / ack (`channel_ack`/`mark_unread`) — transport
- [ ] Embeds résolus (`embeds_resolved`) — transport
- [ ] Reply confinement — core

### Messages liste / rendu (crate: ui, core)
- [ ] Rendu stream messages (pagination backward) — ui
- [ ] Forward paging (detached windows) — ui
- [ ] Open at first unread + mark read — ui
- [ ] Jump-to-message / Jump to Present — ui
- [ ] Position memory (session) — ui
- [ ] Composer clearance — ui
- [ ] Reconnect ready (clear cache + force-reload) — ui, transport

### DM (crate: core, transport, ui)
- [ ] Liste DM (`GET /api/dm`) — transport
- [ ] Créer 1-on-1 (`POST /api/dm`) — transport
- [ ] Créer groupe (`POST /api/dm/group`) — transport
- [ ] Envoyer/éditer/supprimer msg DM — transport
- [ ] Réactions DM — transport
- [ ] Soft-close/reopen — core
- [ ] Ajouter/leave/kick membre groupe — transport
- [ ] Transfer owner — transport
- [ ] Metadata groupe (name/icon) — transport
- [ ] Invite space (carte) — transport
- [ ] Tombstone (Deleted User) — core
- [ ] Messages système — core, protocol
- [ ] Owner-only routing — core

### Uploads / fichiers (crate: transport, core)
- [ ] Protocole tus (upload resumable `/api/files`) — transport
- [ ] Service fichiers (`GET /api/uploads/:filename`) — transport
- [ ] Attachments messages — core
- [ ] Reprise upload après interruption — transport

### Layout sidebar (crate: core, ui)
- [ ] Space layout + folders (`PUT /api/users/@me/space-layout`) — transport
- [ ] Multi-tab sync (`space_layout_updated`) — transport

### i18n + erreurs (crate: ui, protocol)
- [ ] i18n de/en/pt/ru/zh — ui
- [ ] Mapping ErrorCode → messages (describeErrorCode) — protocol, ui

### WebSocket de base (crate: transport)
- [ ] Handshake auth < 10s + `ready` — transport
- [ ] Heartbeat ping/pong — transport
- [ ] Reconnexion exponentielle + re-sync — transport

## P1 — V1 importante

### Voix / vidéo (crate: media)
- [ ] Join/leave voice (`voice_join/leave`) — media
- [ ] Voice state / status — media
- [ ] Modération voix (mute/deafen/move/disconnect) — media
- [ ] DM call (dm_call_*) — media
- [ ] LiveKit rooms (token + signaling) — media
- [ ] Device selection (mic/speaker/camera) — media
- [ ] Audio pipeline (cpal/rodio) — media
- [ ] Bitrate matrix — media

### Social / amis (crate: core, transport)
- [ ] Demande d'ami / accepter / refuser / annuler — transport
- [ ] Retirer ami — transport
- [ ] Liste amis / demandes — transport
- [ ] Découverte / recherche users — transport
- [ ] Mutuals — transport
- [ ] user_updated broadcast — transport
- [ ] WS social events — transport
- [ ] Fédération amis (5 relay events) — transport

### Search (crate: core, transport, ui)
- [ ] Recherche canal / DM — transport
- [ ] Messages around (jump) — transport
- [ ] Filtres (q/from/has/before/after) — transport
- [ ] Hydratation — core
- [ ] SearchPopover (client) — ui
- [ ] Jump-to-message — ui

### Admin (crate: core, transport, ui)
- [ ] Instance info (public) — transport
- [ ] Settings général / streaming — transport
- [ ] User list / promote / demote / reset-password / delete — transport
- [ ] Invite links CRUD — transport
- [ ] Peering approvals — transport
- [ ] Storage stats / cleanup — transport
- [ ] Instance update-status — transport
- [ ] Telemetry — transport

### Fédération (crate: core, transport)
- [ ] S2S HMAC auth (authenticateS2SPeer) — transport
- [ ] Peer handshake — transport
- [ ] Relay événements/messages — transport
- [ ] Epoch guard (fetchPeerEpoch) — transport
- [ ] Client multi-instance (origin-aware, fan-out, LWW layout) — core

### Présence / statut (crate: core, transport)
- [ ] Statut choisi (online/idle/dnd) — transport
- [ ] Statut live (WS auth) — transport
- [ ] connect/disconnect (grace 5s) — transport
- [ ] Replica presence — core
- [ ] selfStatus (session vs trueHome) — core
- [ ] showActivity toggle — transport
- [ ] Broadcast scope — core

### Sounds / notifications (crate: ui, media)
- [ ] Cues audio (Ogg) + AudioManager — media, ui
- [ ] Message alert rule — core
- [ ] Notification policy (all/mentions/nothing + mute) — core
- [ ] Mass mention stamp — protocol
- [ ] DND gate — core
- [ ] Notification settings REST + WS — transport
- [ ] voice cues / DM call cues — media
- [ ] Desktop notifications — ui

### Explore / découverte (crate: core, transport, ui)
- [ ] Explore spaces (`GET /api/spaces/explore`) — transport
- [ ] Join request workflow — core

### Embeds (crate: core, ui)
- [ ] Embeds de liens (`embeds_resolved`) — transport
- [ ] Rendu embeds (dimension reservation) — ui

## P2 — V2+

- [ ] Partage d'écran (screen capture, gap Wayland) — media
- [ ] Directory / Outer Space — core, transport
- [ ] Project hub — core
- [ ] Telemetry opt-in / metrics — core
- [ ] Owner title — transport
- [ ] Attach-proof (ré-attach fédération) — transport
- [ ] Activities (détection desktop) — core
- [ ] Auto-update maison — app
- [ ] Mobile web (N/A natif)

## Notes de dépendances (alignées sur ADR-0002)

- **protocol** : sans dépendance interne (types sérialisés, serde, thiserror).
- **transport** dépend de **protocol** (types) — **PAS de secrets** : c'est `app` qui lit le token du keyring et le passe à `transport` (le transport ignore le stockage).
- **core** dépend de **protocol** — **PAS de transport** (inversion de dépendance via traits quand nécessaire ; `core` expose des ports pour `ui`).
- **ui** dépend de **core** + **protocol** — **PAS de transport** : `ui` n'accède jamais à `transport`, il passe par des ports définis dans `core` (introduits en M1, pas avant — YAGNI).
- **secrets** : indépendant (keyring), utilisé par `app` uniquement.
- **media** (LiveKit) indépendant du cœur chat, activable après M1 (stub en M0).
- **app** : câblage — dépend de core, transport, secrets, ui, media ; lit le token du keyring et l'injecte dans `transport`.
- **fédération** (origin-aware) est la partie la plus complexe ; à introduire après le mono-instance stable.

VERDICT: COMPLETE — backlog P0/P1/P2 dérivé de feature-parity.md, organisé par crate et dépendances.