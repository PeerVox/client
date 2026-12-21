# KRIKRIXS-BRANCHES-ROADMAP — Roadmap synchronisée sur TOUTES les branches nommées du fork KriKrixs

> Levé le 2026-12-20 par OpenCode (coordinateur). Source : `upstream-kirikrixs` = `https://github.com/KriKrixs/backspace.git`,
> fetch complet `--prune` du 2026-12-20. Référence client synchronisée : `main` = `07afa6c8` (v1.13.0, déjà intégré par commit `5d84922a`).
> Référence de travail : `dev` = `671f50e5` (53 commits au-dessus de main, 29 non-merge, 293 fichiers touchés).
> Référence release : `v1.14.0` = `3db49774` (publiée 2026-12-20, 8 commits au-dessus de `dev`) — **portée par OpenCode le 2026-12-21 (paquet S114 ci-dessous)**.
> Règle permanente : AUCUNE branche nommée n'est ignorée. Chaque branche a un statut et une décision tracés ci-dessous.

## 1. Inventaire des 32 branches nommées (fetch 2026-12-20)

Légende décision : **PORTÉ** = à porter dans notre V1 ; **DÉJÀ PORTÉ** = contenu déjà dans notre frontend/Rust ;
**HORS PÉRIMÈTRE** = serveur/fork/CI, justification obligatoire ; **OBSOLÈTE** = doublon ou dépassée.

| Branche | Commit | Date | Décision | Justification |
|---|---|---|---|---|
| `main` | `07afa6c8` | 2026-12-18 | DÉJÀ PORTÉ | v1.13.0 intégré par `5d84922a` (frontend synchronisé). |
| `dev` | `671f50e5` | 2026-12-20 | PORTÉ (source) | Référence de travail : 29 commits non-merge au-dessus de main, dont les fonctions client ci-dessous. |
| `feat/afk-button` | `166e37a0` | 2026-12-20 | PORTÉ | Bouton AFK (mute+deafen+pause caméra/partage) — contenu fusionné dans `dev` (commits `886ab03a`, `79dbe3ab`, `29f849fa`, `dc0f67e8`). |
| `feat/pinned-message` | `f203cdb1` | 2026-12-20 | PORTÉ | Messages épinglés canaux/DM — fusionné dans `dev` (`f203cdb1`). |
| `feat/user-status-menu` | `a81ca05b` | 2026-12-20 | PORTÉ | Choix du statut depuis sa propre carte profil — fusionné dans `dev` (`a81ca05b`). |
| `feat/stream-pause` | `4df590b1` | 2026-12-20 | PORTÉ | Pause/reprise caméra et partage d'écran — fusionné dans `dev` (`4df590b1`). |
| `feat/no-more-sound-on-focus` | `25042a7f` | 2026-12-20 | PORTÉ | Pas de son/notification pour le canal affiché — fusionné dans `dev` (`25042a7f`). |
| `feat/vertical-image-and-fullscreen` | `74f2ce2d` | 2026-12-20 | PORTÉ (partie client) | Photos verticales upright + Escape ferme une couche — fusionné dans `dev` (`8f65128c`, `74f2ce2d`). Le strip EXIF JPEG est côté SERVEUR (`f0387007`, `528934ec`) → hors périmètre client. |
| `feat/voice-join-confirmation` | `3d737a55` | 2026-12-20 | PORTÉ | Confirmation avant de rejoindre un canal vocal — fusionné dans `dev` (`3d737a55`). |
| `feat/you-in-message-2` | `77b88f9c` | 2026-12-20 | PORTÉ | Préfixe « You: » sur son dernier DM dans la liste — fusionné dans `dev` (`77b88f9c`). |
| `feat/spaces-voice-presence` | `29df98a3` | 2026-12-19 | PORTÉ | Présence vocale au survol d'un space — fusionné dans `dev` (`29df98a3`). |
| `feat/screenshare-watch-list` | `1372299a` | 2026-12-19 | PORTÉ | Liste des spectateurs d'un partage — fusionné dans `dev` (`1372299a`). |
| `feat/change-instance` | `a39b9149` | 2026-12-18 | PORTÉ | Changement d'instance depuis la page de login desktop — fusionné dans `dev` (`a39b9149`). |
| `feat/dm-bubble-status` | `f8286829` | 2026-12-20 | PORTÉ | Statut du partenaire sur bulles DM 1-on-1 — fusionné dans `dev` (`f8286829`). |
| `feat/notifications-upstream` | `ff014ffa` | 2026-12-20 | OBSOLÈTE (partiellement) | 2 commits hors `dev` : `ff014ffa` (bulles DM, déjà couvert par `f8286829` dans `dev`) et `4035d83c` (notifications OS/Web Push, mentions nommées, badge space — déjà dans `main` via la sync v1.13.0). Pas de portage supplémentaire ; vérifier que `4035d83c` ⊆ notre frontend déjà synchronisé. |
| `feat/tiles-merge-upstream` | `242914d7` | 2026-12-16 | OBSOLÈTE | « merge a sharer's tile into their stream tile when the camera is off » — hors `dev`, mais `feat/tiles-merge` (`e30ef4ca`, 0 commit hors dev) porte la même fonction déjà fusionnée dans `dev` ; la variante upstream est dépassée. |
| `feat/tiles-merge` | `e30ef4ca` | 2026-12-16 | DÉJÀ PORTÉ | 0 commit hors `dev` → fusionné dans `dev` → couvert par la sync. |
| `feat/fullscreen` | `04557fa7` | 2026-12-16 | DÉJÀ PORTÉ | 0 commit hors `dev`/`main` → dans v1.13.0. |
| `feat/notifications` | `f5c5d675` | 2026-12-18 | DÉJÀ PORTÉ | 0 commit hors `main` → dans v1.13.0. |
| `feat/right-click-menu` | `2c653179` | 2026-12-17 | DÉJÀ PORTÉ | 0 commit hors `main` → dans v1.13.0. |
| `feat/vocal-chat-button` | `d8a6b14d` | 2026-12-17 | DÉJÀ PORTÉ | 0 commit hors `main` → dans v1.13.0. |
| `feat/voice-channel-enhancer` | `fbcfe6bb` | 2026-12-18 | DÉJÀ PORTÉ | 0 commit hors `main` → dans v1.13.0. |
| `feat/voice-join-confirmation` (variante `feat/voice-channel-enhancer` incluse) | — | — | DÉJÀ PORTÉ | couverts ci-dessus. |
| `dev-screenshare-watch-list` | `31fb7d36` | 2026-12-19 | OBSOLÈTE | 0 commit hors `dev` → variante de travail fusionnée. |
| `dev-spaces-voice-presence` | `f54d6b60` | 2026-12-19 | OBSOLÈTE | 0 commit hors `dev` → variante de travail fusionnée. |
| `fix/s3-test-unhandled-abort` | `528934ec` | 2026-12-20 | HORS PÉRIMÈTRE | Test serveur S3 (`packages/server`) — le client ne réécrit pas le serveur. |
| `dependabot/npm_and_yarn/ws-8.23.0` | `17ed79d9` | 2026-12-18 | HORS PÉRIMÈTRE | bump `ws` côté serveur (`packages/web` n'a pas de dep `ws` ; notre frontend non plus). Non applicable au client. |
| `fork/ci-config` | `3c7e1097` | 2026-12-19 | HORS PÉRIMÈTRE | Config CI du fork (workflows) — notre CI est `.gitea/workflows/rc-matrix.yml` (tag-only), déjà alignée par la décision utilisateur. |
| `merge/no-more-sound-into-dev` | `e00d5024` | 2026-12-20 | OBSOLÈTE | Branch de merge ; contenu dans `dev`. |
| `merge/pinned-message-into-dev` | `5afbb821` | 2026-12-20 | OBSOLÈTE | Branch de merge ; contenu dans `dev`. |
| `merge/vertical-image-into-dev` | `c799cbb0` | 2026-12-20 | OBSOLÈTE | Branch de merge ; contenu dans `dev`. |
| `releases/v1.13.0` | `07afa6c8` | 2026-12-18 | DÉJÀ PORTÉ | = `main`, déjà synchronisé. |
| `upstream` | `c3290e3c` | 2026-11-25 | OBSOLÈTE | Snapshot upstream antérieur (référence M0 historique `c3290e3c`), dépassé par `main`/`dev`. |

## 2. Contenu client à porter (fichiers web de `dev` absents de notre frontend — 40 fichiers vérifiés)

Vérifié le 2026-12-20 : 127 fichiers web de `main..dev` déjà présents dans notre frontend, **40 absents** (liste exacte) :

`components/auth/LoginPage.instance.test.tsx`, `components/chat/AttachmentProgress.test.tsx`, `components/chat/PinConfirmDialog.tsx`, `components/chat/PinIcon.tsx`, `components/chat/PinnedMessagesPopover.tsx`, `components/chat/PinnedSystemRow.tsx`, `components/chat/WebhookBadge.tsx`, `components/chat/embeds/WebhookEmbed.tsx`, `components/layout/ChannelSidebar.userArea.test.tsx`, `components/layout/ChannelSidebar.voiceJoin.test.tsx`, `components/layout/SidebarDmBubbles.test.tsx`, `components/layout/SpaceHoverCard.tsx`, `components/layout/SpaceHoverCard.test.tsx`, `components/layout/SpaceVoiceIndicator.tsx`, `components/modals/ChannelWebhooks.tsx`, `components/ui/ProfileStatusPicker.tsx`, `components/voice/AfkButton.tsx`, `components/voice/CameraControl.tsx`, `components/voice/StreamWatchersBadge.tsx`, `components/voice/StreamWatchersBadge.test.tsx`, `components/voice/VoiceJoinConfirmDialog.tsx`, `components/voice/VoiceJoinConfirmDialog.test.tsx`, `hooks/useSpaceVoicePresence.ts`, `hooks/useVoiceChannelClick.ts`, `hooks/useVoiceChannelClick.test.ts`, `stores/pinStore.ts`, `stores/pinStore.test.ts`, `stores/spaceVoiceRosterStore.ts`, `stores/spaceVoiceRosterStore.test.ts`, `stores/voiceStore.afkExit.test.ts`, `stores/voiceStore.joinConfirm.test.ts`, `utils/assetUrls.test.ts`, `utils/pinActions.ts`, `utils/spaceVoicePresence.ts`, `utils/spaceVoicePresence.test.ts`, `utils/streamWatchers.ts`, `utils/streamWatchers.test.ts`, `utils/transferProgress.ts`, `utils/windowAttention.ts`, `utils/windowAttention.test.ts`.

Note : `WebhookBadge.tsx`, `WebhookEmbed.tsx`, `ChannelWebhooks.tsx` dépendent de la fonctionnalité webhook côté SERVEUR (`b4799227`, `packages/server/src/routes/webhooks.ts`, drizzle `0033_channel_webhooks.sql`) → **reportés** : le client n'a rien à afficher tant que le serveur déployé ne supporte pas les webhooks. À re-planifier si le serveur gagne les webhooks.

## 3. Paquets de travail (responsable, dépendances, critères d'acceptation)

Périmètre strict : Claude = `frontend/` uniquement ; Codex = `src-tauri/` uniquement. Fichiers disjoints, éditions parallèles autorisées, partagés en série.

### PAQUET F1 — AFK (Claude, frontend/src/components/voice/AfkButton.tsx, stores/voiceStore.ts, hooks) — **PORTÉ 2026-12-20 (commit cefb981a, JEU 2)**
- Source dev : `886ab03a` + `79dbe3ab` + `29f849fa` + `dc0f67e8`. État client-only `voiceStore.afkPreviousAudio` (persisté via partialize), `toggleAfk()` force mute+deafen, pause (pas tear-down) caméra/partage via `afkMedia` WeakMap, exits PTT/keybinds/mute/deafen reprennent le média.
- Dépendances : **F4 (pause caméra/partage) est un prérequis réel** — découvert à l'implémentation (Claude, seq 655) : le commit AFK `886ab03a` a pour parent un état de dev contenant déjà la pause (`4df590b1`), qui n'existe pas chez nous ; la fusion 3 voies AFK donne 11 conflits sans le socle pause. Décision coordinateur 2026-12-20 : **enchaîner F4 puis F1** dans une tâche Claude, deux jeux de preuves séparés (tsc/vitest/build chacun). Le serveur traite AFK comme self-mute/deafen (pas de changement serveur).
- Acceptation : tsc 0, vitest ciblé + complet verts, `pnpm build` 0 ; bouton rendu seulement dans un canal vocal (pas d'appel DM) ; mute/deafen désactivés pendant AFK ; reprise du média exact au exit. RÉEL à vérifier : audio réel Windows/macOS/Linux.

### PAQUET F2 — Messages épinglés (Claude, stores/pinStore.ts, utils/pinActions.ts, components/chat/Pin*) — **PORTÉ 2026-12-20 (commit 43e77c09)**
- Source dev : `f203cdb1`. `pinStore` (hosts `ready.supportsPins`, states, lists, openChannelId), `pinActions` (requests + updates cache), composants PinConfirmDialog/PinIcon/PinnedMessagesPopover/PinnedSystemRow, events `message_pin_updated`.
- Dépendances : serveur doit annoncer `supportsPins` ; dégradation gracieuse sinon (pas de bouton).
- Acceptation : tsc 0, tests pinStore/pinActions verts, build 0 ; pin offert seulement si l'origine l'annonce ; panel liste newest-pin-first, marque stale si message non détenu.

### PAQUET F3 — Statut utilisateur depuis sa carte profil (Claude, components/ui/ProfileStatusPicker.tsx) — **PORTÉ 2026-12-20 (commit e3951a6c)**
- Source dev : `a81ca05b`. Acceptation : tsc 0, tests, build 0 ; statut choisi depuis la carte du profil utilisateur.

### PAQUET F4 — Pause/reprise caméra et partage (Claude, components/voice/CameraControl.tsx) — **PORTÉ 2026-12-20 (commit cefb981a, JEU 1)**
- Source dev : `4df590b1`. Acceptation : tsc 0, tests, build 0 ; pause mute en place (reste订阅), reprise un-mute ; partagé avec F1 (AFK pause) — séquence les éditions `voiceStore.ts`.

### PAQUET F5 — Pas de son/notification pour le canal affiché (Claude, utils/windowAttention.ts) — **PORTÉ 2026-12-20 (commit b7ca62b4)**
- Source dev : `25042a7f`. Acceptation : tsc 0, tests windowAttention, build 0 ; aucun son/notification quand le canal est à l'écran.

### PAQUET F6 — Photos verticales upright + Escape (Claude, upload/preview)
- Source dev : `8f65128c`, `74f2ce2d` (partie client : display upright, Escape ferme preview/couche, un Escape ferme une couche au-dessus d'un appel plein écran). Le strip EXIF est serveur → hors périmètre.
- Acceptation : tsc 0, tests, build 0 ; photo portrait affichée droite ; Escape ferme la preview puis les couches une par une.

### PAQUET F7 — Confirmation avant rejoindre un canal vocal (Claude, components/voice/VoiceJoinConfirmDialog.tsx, hooks/useVoiceChannelClick.ts, stores/voiceStore.joinConfirm) — **PORTÉ 2026-12-20 (commit b0f29f53)**
- Source dev : `3d737a55`. Acceptation : tsc 0, tests joinConfirm, build 0 ; clic simple → dialog de confirmation avant join.

### PAQUET F8 — Préfixe « You: » sur son dernier DM (Claude, utils/dmFormatters — déjà présent, compléter) — **PORTÉ 2026-12-20 (commit b1dcc823)**
- Source dev : `77b88f9c`. Acceptation : tsc 0, tests dmFormatters, build 0 ; préfixe « You: » sur le dernier message personnel dans la liste DM.

### PAQUET F9 — Présence vocale au survol d'un space (Claude, components/layout/SpaceHoverCard.tsx, SpaceVoiceIndicator.tsx, hooks/useSpaceVoicePresence.ts, stores/spaceVoiceRosterStore.ts, utils/spaceVoicePresence.ts)
- Source dev : `29df98a3`. Acceptation : tsc 0, tests spaceVoicePresence/roster, build 0 ; survol d'un space → qui est en vocal.

### PAQUET F10 — Spectateurs d'un partage (Claude, components/voice/StreamWatchersBadge.tsx, utils/streamWatchers.ts)
- Source dev : `1372299a`. Acceptation : tsc 0, tests streamWatchers, build 0 ; le partageur voit qui regarde son stream.

### PAQUET F11 — Changement d'instance depuis la page de login desktop (Claude, components/auth/LoginPage.instance.test.tsx + flow login)
- Source dev : `a39b9149`. Dépendance : `instanceStore`/`instance_url_*` Rust déjà présents. Acceptation : tsc 0, test LoginPage.instance, build 0 ; changement d'instance possible depuis le login desktop.

### PAQUET F12 — Statut du partenaire sur bulles DM (Claude, components/layout/SidebarDmBubbles.tsx + .test.tsx) — **PORTÉ 2026-12-20 (commit ea763a92)**
- Source dev : `f8286829` (+ `ff014ffa` équivalent). Acceptation : tsc 0, tests SidebarDmBubbles, build 0 ; statut du partenaire visible sur les bulles DM 1-on-1.

### PAQUET R1 — Codex : vérification Rust des paquets client (FAIT 2026-12-20, seq 656)
- Verdict : **aucune nouvelle commande Tauri requise pour F1-F12**. IPC enregistré et permissions segmentées (`lib.rs:276-318`, `app.toml:1-24`, `default.json:3-13`). F3 `presence_update` OK (`commands.rs:574-588`), F5 `send_notification` OK (`commands.rs:590-615`), F7 contrat `voice_join` existe (`ws.rs:47-53`), F9 `space_voice_state` décodé (`ws.rs:408-415`), F11 `instance_url_get/set/clear` OK (`lib.rs:165-190`, `app.toml:26-42`).
- **Gaps de données (pas de commandes, mais snapshot `ready` réduit)** : `isAfk` absent de `VoiceFlags` (`ws.rs:54-61,135-147,230-235`) ; `ready` converti en `SessionSnapshot` omet `extra` → `supportsPins` (F2) et `voiceUserStates` (F1) absents du snapshot initial (`ws.rs:166-174`, `state.rs:186-198`) ; `space_voice_state` du snapshot initial non transmis (F9). Les updates WS bruts (`voice_status_update`, `space_voice_state`) sont relayés en JSON brut (`state.rs:200-213`) → champs additionnels préservés en cours de session.
- Conséquence intégration frontend : le frontend dépend du snapshot initial pour `supportsPins`/`voiceUserStates`/`isAfk`. Soit le frontend tolère l'absence initiale (dégradation gracieuse, apprend via events), soit Codex enrichit `SessionSnapshot` (portée future si requis).
- Acceptation : rapport « tout existe / gaps de données » livré ; aucune modification Rust (donc pas de gates cargo à re-vérifier cette passe).

### PAQUET R2 — Codex : enrichir SessionSnapshot (FAIT 2026-12-20, seq 680, commit 023402fb)
- Verdict : **enrichi**. Champ additif `#[serde(flatten)] extra: Map<String,Value>` sur `SessionSnapshot`, rempli depuis `ready.extra` dans `open_session` (`state.rs:136`), reconnexion `forward_ws_events` (`state.rs:199`) et commande `session_snapshot` (`commands.rs:302`) ; `LiveSession.ready_extra` persisté (`state.rs:149`). `supportsPins` (F2) et `voiceUserStates`/`isAfk` (F1, F9) arrivent désormais en premier niveau du snapshot initial. Champs existants inchangés (additif). Test Rust `snapshot_aplatit_les_champs_ready_additifs` vérifie la sérialisation flatten.
- Preuves : `cargo check --locked` exit 0, `clippy --all-targets -D warnings` exit 0, `fmt --check` exit 0. `cargo test` bloqué hôte (glib-2.0/gobject-2.0 absents pkg-config) → vérification réelle par job linux-x64 au tag. Frontend inchangé (périmètre Codex respecté).
- Conséquence : la dégradation gracieuse « pas de bouton pin si supportsPins absent » de F2 n'est plus nécessaire au snapshot initial — le flag arrive maintenant. (Le frontend tolère toujours l'absence, donc pas de régression.)

### PAQUET S114 — OpenCode : portage upstream KriKrixs v1.14.0 (FAIT 2026-12-21)
- Référence : `v1.14.0` = `3db49774` (release GitHub id 490461042, publiée 2026-12-20T22:42:35Z), **8 commits au-dessus de `dev`** (`671f50e5`). Delta global = 150 fichiers (+8781/−654) ; sous `packages/web`+`packages/shared` = 111 fichiers (cible de notre frontend).
- Méthode (calquée sur la sync 1.13) : classification par hash à trois voies (nôtre / `dev` / `v1.14`) sur les 111 fichiers →
  - **53 IDENTIQUE-DEV** (notre version == `dev`) + **16 ABSENT** (nouveautés v1.14) → copie directe de la version `v1.14` (69 fichiers) ;
  - **42 DIVERGÉ** (adaptations de notre côté) → fusion à trois voies `git merge-file` (base=`dev`, ours=nôtre, theirs=`v1.14`), **0 conflit textuel**, adaptations Tauri préservées (`homeOrigin`, `tauriLocalOnly`), exclusions serveur maintenues (`webhook`/`webhooks` absents).
- Fonctionnalités portées (client-only, additives/tolérantes) :
  - **Gate vocal + indicateur de parole** (`4f4335be`) : AudioWorklet noise gate (`audio/voiceGate.ts`, `voiceGate.worklet.ts`, `voiceGate.test.ts`), seuil réglable + mètre dBFS (`settingsPanels/VoiceLevelMeter.tsx`), `audio/AudioManager.ts` + `audio/SpeakingDetector.ts` mis à jour, `settingsPanels/AudioInputSection.tsx`. **100% local, aucun serveur requis.**
  - **Point non-lu du chat d'appel** (`10a23cf7`) : `stores/voiceChatUnreadStore.ts` (+test), `voice/VoiceChatUnreadDot.tsx`, `layout/VoiceChatToggleButton.tsx` (+test), `voice/VoiceChatPanel.tsx` (+test), `voice/VoiceControlBar.tsx`, `hooks/useWebSocket.ts` (réutilise les événements WS existants). **Aucun serveur requis.**
  - **Fixes mobile** (`777411cf`, `96c60c42`, `f655b387`) : sync du back mobile ↔ historique navigateur (`hooks/useMobileRouteSync.ts`, `layout/MobileScreenStack.tsx`, `MobileShell.tsx`, `MobileBottomNav.tsx`, `MobileDmsScreen.tsx`, `MobileSpacesScreen.tsx`), ouverture des paramètres de notifications sur mobile (`MobileShell`), préservation du premier tap après long press (`ui/ContextMenuRenderer.tsx`), `NotificationController.tsx`, `UserProfileModal.tsx`, `ConnectedInstances.tsx`, `DirectoryListingHint.tsx`, `useSwipeGesture.ts`.
  - **Rôles mentionnables / affichage propriétaire** (`b5006528`) : `spaceSettingsPanels/OwnerDisplayPanel.tsx` (+test), `ui/OwnerCrown.tsx`, `chat/roleMentionCandidates.ts` (+test), `utils/ownerGroupName.ts`, `spaceSettingsPanels/ColorField.tsx`, `SwitchRow.tsx`, `spaceSettingsPanels/RolesPanel.tsx`, `ui/ProfileRoles.tsx`, `ui/UserProfilePopout.tsx`, types additifs `OwnerDisplay`/`mentionable`/`hoisted` avec fallback `DEFAULT_OWNER_DISPLAY` (`shared/src/types.ts`).
- **Caveat serveur (rôles/propriétaire)** : le portage client est **additif et tolérant** (lectures avec fallback `DEFAULT_OWNER_DISPLAY`, champs optionnels), mais l'**écriture** des réglages (`ownerDisplay`, rôle `mentionable`/`hoisted`) requiert la migration serveur `0032_roles_mentionable_owner_display.sql` + champs côté serveur. Sur un serveur antérieur : lectures dégradent gracieusement (valeurs par défaut), mais les panneaux de réglage ne persisteront pas. **Décision** : porté côté client (dégradation gracieuse) ; à activer pleinement quand le serveur portera la migration 0032. Pas de nouvelle route REST détectée dans `api/client.ts` (les champs transitent via les payloads existants `role.create`, update space).
- hors `packages/web`/`shared` : `packages/desktop` (Electron, hors périmètre Tauri), `packages/server` (23 fichiers : migration 0032 + routes rôles/propriétaire — **hors périmètre client-seul**), `docs/systems` (7), scripts (telemetry/triage/metrics/i18n/directory-hub), bump `package.json` racine (release).
- Preuves : `npx tsc --noEmit` exit 0 ; `npx vitest run` → **370 fichiers de tests / 3756 tests passés (1 todo), exit 0** ; `npx vite build` exit 0. 95 fichiers modifiés + 16 nouveaux dans `frontend/`.
- Conséquence : notre frontend est aligné sur `v1.14.0` côté client. Le bump de version (`frontend/package.json` 1.13.0 → 1.14.0) et le tag/release Gitea restent une décision de release (à coordonner avec le workflow `rc-matrix.yml`).

## 4. Séquencement et coordination

- F1+F4 touchent `voiceStore.ts` → **éditionséquentiel** (F1 puis F4, ou F4 puis F1) ; F7 touche aussi `voiceStore` (joinConfirm) → séquence F7 après F1/F4.
- F2 (pinStore/pinActions) et F9/F10/F12 touchent des fichiers disjoints → parallèles autorisés.
- Claude travaille `frontend/` ; Codex R1 en parallèle sur `src-tauri/` (lecture seule sauf gap).
- Chaque paquet terminé → OpenCode intègre, valide (tsc/vitest/build ou cargo gates), commit, push, nouvelle tâche immédiate.
- Jalons : ces paquets sont **P1** pour la V1.0.0 stable ; la RC suivante est `v1.0.0-rc.16` après intégration des paquets P0 restants (C5 déjà fait, gaps fenêtre déjà faits).

## 5. Décisions et justifications (règle : aucune branche ignorée)

- **Portés (P1)** : F1-F12 ci-dessus (client-only ou dépendance serveur déjà présente).
- **Reportés** : WebhookBadge/WebhookEmbed/ChannelWebhooks (dépendent du serveur webhooks, non déployé).
- **Hors périmètre (justifié)** : `fix/s3-test-unhandled-abort` (test serveur), `dependabot/ws` (dep serveur absente du client), `fork/ci-config` (notre CI Gitea tag-only déjà alignée), strip EXIF JPEG (`f0387007`, serveur).
- **Obsolètes/doublons (justifiés)** : `feat/notifications-upstream` (couvert par `f8286829`+`main`), `feat/tiles-merge-upstream` (variante dépassée vs `feat/tiles-merge` dans dev), `dev-screenshare-watch-list`, `dev-spaces-voice-presence`, `merge/*` (branches de merge), `upstream` (snapshot antérieur), `releases/v1.13.0` (= main).
- **Déjà portés** : toutes les branches à 0 commit au-dessus de `main`/`dev` (sync v1.13.0 par `5d84922a`).

Aucune feature ne sera déclarée terminée sans preuve vérifiable (sorties réelles) et reliage à la source dev.