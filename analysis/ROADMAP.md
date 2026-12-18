# ROADMAP — Client Backspace RS vers V1.0.0

Dérivé de `analysis/BACKLOG.md` et `analysis/feature-parity.md`.
Approche : jalons incrémentaux, chaque jalon = preuves de fonctionnement (tests) avant validation. OpenCode coordonne ; Claude Code porte le frontend upstream ; Codex implémente le backend Rust-Tauri.

## M0 — Squelette & fondations (cible : semaine 1-2)

**Objectif** : workspace Cargo fonctionnel, transport minimal, auth de base.

- Workspace 7 crates (protocol, core, transport, media, secrets, ui, app) compilant.
- `protocol` : types DTO REST + événements WS + ErrorCode + snowflake (serde).
- `transport` : client reqwest (rustls) + client WS (tokio-tungstenite) minimal.
- `secrets` : keyring (stocker/recupérer token).
- `app` : point d'entrée, config, wiring.
- **Auth** : login/register, JWT Bearer, handshake WS `auth` < 10s + `ready`, heartbeat.
- **Preuve** : `cargo test` + connexion réelle à une instance Backspace de test (login → WS ready).

**Critères de validation** : build OK, tests unitaires protocol/transport, connexion WS réelle établie.

## M1 — Chat de base mono-instance (cible : semaine 3-5)

**Objectif** : spaces/channels/messages lisibles et envoyables, UI minimale Iced.

- `core` : stores Space/Channel/Message/Auth (état mono-instance).
- `transport` : routes spaces/channels/messages (CRUD + liste + pagination).
- `ui` : Iced minimal — sidebar spaces/canaux, liste messages, composer envoi.
- Messages : envoi (REST + WS `message_create`), réception temps réel, pagination backward, mark-read.
- Permissions : bits + computePermissions (gating UI de base).
- **Preuve** : envoi/réception de messages en temps réel contre instance de test ; tests d'intégration transport.

**Critères** : chat fonctionnel mono-instance ; tests envoi/réception ; UI navigable.

## M2 — DM, invites, membership, rôles (cible : semaine 6-8)

**Objectif** : conversations privées + gestion des espaces complète.

- DM : 1-on-1 + groupe, envoi/réception, tombstones, messages système.
- Invites : génération, join par code, public join, join request.
- Membership : leave/kick/ban/unban.
- Rôles : CRUD, assignation, hiérarchie, overrides.
- Uploads tus : upload resumable + service fichiers.
- **Preuve** : DM fonctionnel ; invite → join testé ; rôles appliqués ; upload fichier.

**Critères** : DM + invites + rôles opérationnels ; tests d'intégration.

## M3 — Voix/vidéo LiveKit (cible : semaine 9-11)

**Objectif** : appels vocaux et DM call.

- `media` : intégration SDK LiveKit 0.13, rooms par voice channel / DM call.
- voice_join/leave/state/status ; modération voix.
- dm_call (start/accept/reject/end) ; device selection ; audio pipeline (cpal/rodio).
- **Preuve** : appel vocal entre deux clients ; tests signalisation.

**Critères** : voix fonctionnelle ; DM call opérationnel.

**Risque** : build libwebrtc lourd ; pinner versions 0.x.

## M4 — Social, search, présence, sons (cible : semaine 12-14)

**Objectif** : fonctionnalités sociales et confort.

- Social : amis, demandes, découverte, mutuals.
- Search : canal/DM/around, jump-to-message.
- Présence : statuts, replica presence, broadcast.
- Sounds : cues audio, notification policy, DND gate.
- Embeds : résolution + rendu.
- **Preuve** : amis/search/présence/sons testés.

**Critères** : fonctionnalités sociales opérationnelles.

## M5 — Fédération multi-instance (cible : semaine 15-18)

**Objectif** : interopérabilité avec instances distantes.

- Origin-aware routing (getApiForOrigin, instanceStore, federationStore).
- S2S : handshake, relay, epoch guard.
- Fan-out explore/directory ; layout LWW.
- Relay événements (messages, présence, amis, space_invite).
- **Preuve** : deux instances s'échangent messages/présence ; tests fédération.

**Critères** : fédération mono→multi-instance fonctionnelle.

**Risque** : partie la plus complexe ; à ne pas démarrer avant mono-instance stable.

## M6 — Admin, polish, packaging (cible : semaine 19-22)

**Objectif** : administration + distribution.

- Admin : settings, users, invites CRUD, peering approvals.
- Polish : UI complète, erreurs, i18n, accessibilité.
- Packaging : cargo-dist 0.34.0 (Win/macOS/Linux) ; signature ; auto-update (maison, V2 si nécessaire).
- **Preuve** : admin opérationnel ; binaires buildés sur 3 OS ; cargo-audit propre.

**Critères** : V1.0.0 candidate — parité fonctionnelle P0+P1 atteinte.

## V1.0.0 — Critères de release

- Parité fonctionnelle **P0 complète** + **P1 majeure** (voice, social, search, admin, fédération de base).
- Tests d'intégration transport/protocol verts ; cargo-audit sans vulnérabilité critique.
- Binaires multiplateforme (Win/macOS/Linux) via cargo-dist.
- Documentation utilisateur + guide d'installation.
- Licence AGPL-3.0 respectée.

**État actuel :**
- Parité fonctionnelle : **NON COMPLÈTE** (DM, groupes, appels, social, invitations, présence, admin et notifications manquent dans l'interface)
- Tests d'intégration : **NON VÉRIFIÉS**
- cargo-audit : **NON VÉRIFIÉ**
- Binaires multiplateforme : **NON VÉRIFIÉS**
- Documentation utilisateur : **✅ COMPLÈTE** (CHANGELOG.md, README.md, docs/)
- Licence AGPL-3.0 : **✅ RESPECTÉE**

**Blocages corrigés :**
- Backend keyring OS : **✅ CORRIGÉ** — `Unavailable` au lieu de map mémoire (V1.0.0-FIXES-5)
- Test `overwrite` isolé : **✅ CORRIGÉ** — mock isolé par test (V1.0.0-FIXES-5)

**Prochaines étapes :**
1. Compléter la parité fonctionnelle P0/P1 (DM, groupes, appels, social, invitations, présence, admin, notifications)
2. Vérifier les tests d'intégration transport/protocol
3. Exécuter cargo-audit
4. Vérifier les binaires multiplateforme (Win/macOS/Linux) via cargo-dist
5. Valider la V1.0.0

## Jalons de validation (règle Herdr)

- Chaque jalon M0→M6 exige des **preuves de fonctionnement** (tests + exécution réelle) avant validation par OpenCode.
- Revues croisées : Claude Code revoie l'implémentation Codex ; Codex revoie la conception Claude.
- Aucun merge sans autorisation utilisateur ; pas de contournement CI.
- Backlog (`BACKLOG.md`) et roadmap (`ROADMAP.md`) maintenus à jour par OpenCode.

## Autonomie

- OpenCode enchaîne automatiquement les tâches validées jusqu'à V1.0.0.
- Sollicitation utilisateur uniquement pour : blocages réels, opérations sensibles (merge, release, credentials), décisions structurantes (choix Iced vs egui, licence, stratégie auto-update).

**AMBIGU** : les durées sont indicatives (dépendent de la stabilité du fournisseur et de la complexité LiveKit/fédération). Le choix Iced vs egui doit être tranché par un spike en M0/M1. La fédération (M5) est le risque majeur.

VERDICT: COMPLETE — roadmap M0→V1.0.0 avec jalons, critères de validation, risques et règle d'autonomie.