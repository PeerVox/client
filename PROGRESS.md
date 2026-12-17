# PROGRESS — Avancement réel

Dernière mise à jour : 2026-12-16 (Phase 1 en cours, bascule partielle en direct).

## Référence upstream

- Commit : `c3290e3c8c1077dbaefc71d215113406096eaafe`
- Version : v1.12.0 (2026-11-25)
- Clone de référence : `/home/ai/projects/backspace-upstream` (lecture seule)
- Licence : AGPL-3.0-only

## Environnement

- Rust : `rustc 1.100.1`, `cargo 1.100.1` (stable, minimal + clippy + rustfmt)
- cargo-audit 0.23.0 installé
- Graphify installé, graphe code construit (10 299 nœuds, 310 communautés)
- Gitea : accès API OK (user `thelasky`), SSH OK (user `gitea`, clé `herdr-ollama`)
- Dépôt cible : cloné (vide), branche `main`

## Phase 1 — avancement

| Chantier | Origine | État | Livrable |
|---|---|---|---|
| Cartographie Graphify | Hermes (direct) | **FAIT** | `analysis/graphify/` (graph.json, GRAPH_REPORT.md) |
| Client web | **Hermes (direct)** | **FAIT** | `analysis/web-client.md` |
| Stack Rust | agent deleg_3943ca5b | **FAIT (VERDICT COMPLETE)** | `analysis/rust-stack.md` (Iced 0.14 + Tokio + reqwest/rustls + tungstenite + LiveKit SDK, workspace 7 crates) |
| Protocole REST | **Hermes (direct, script déterministe)** | **FAIT** | `analysis/protocol-rest.md` (159 routes) + `_rest_routes.json` |
| Protocole WebSocket | **Hermes (direct)** | **FAIT** | `analysis/protocol-ws.md` |
| Auth / uploads / fédération | **Hermes (direct)** | **FAIT** | `analysis/protocol-auth.md` |
| Desktop code natif | **Hermes (direct)** | **FAIT** | `analysis/desktop-native.md` |
| Desktop packaging | **Hermes (direct)** | **FAIT** | `analysis/desktop-packaging.md` |
| **Matrice de parité fonctionnelle** | **Hermes (direct)** | **quasi-terminée** | `analysis/feature-parity.md` — 25 domaines P0/P1/P2 ; 10 docs enrichis en profondeur (spaces/permissions/DM/voix/social/admin/search/message-list/sounds/activity) ; ~13 docs grounded via analyses protocole |
| Parité A2 (agent, complément) | agent deleg_3943ca5b | **FAIT (23 Ko)** | `analysis/feature-parity-partA2.md` (conservé comme source complémentaire) |

## Consolidation M0 (après retours agents)

- Docs de consolidation produites dans `analysis/` : `PROTOCOL.md`, `ARCHITECTURE.md`, `BACKLOG.md`, `ROADMAP.md` (+ `FEATURE_PARITY.md` à la racine).
- Revue croisée indépendante du protocole : Codex (M0-8A) → `analysis/review-protocol.md`.
- LOT B parité (13 docs systems + décisions) : Claude (M0-5B) → `analysis/feature-parity-partB.md`.
- Validation M0 (M0-8) après retours des deux agents.

## Blocages / risques

- **Fournisseur instable** : fenêtres d'indisponibilité (~20 min) tuant les agents en vol — 7 échecs cumulés (protocole, desktop ×2, parité ×4). Mitigation : tâches en lots + écriture incrémentale. **Bascule en direct décidée** pour les chantiers desktop (terminés). Si nouvelle vague d'échecs, les chantiers restants basculeront aussi en direct.
- `AGENTS.md` : écriture bloquée par protection de fichier (approbation utilisateur requise).
- 33 fichiers `.sql` non extraits par Graphify (tree_sitter_sql manquant) — non bloquant pour la cartographie client.

## Journal

- 2026-12-15 : initialisation dépôt, clone upstream, installation Rust, lancement Phase 1.
- 2026-12-16 : Graphify terminé ; desktop basculé en direct et TERMINÉ (desktop-native.md, desktop-packaging.md) ; protocole découpé en 3 lots, parité en 3 lots (A1/A2/B) relancés ; stack Rust et web en cours.
- 2026-12-16 (soir) : règles d'orchestration inscrites (ORCHESTRATION.md + mémoire) ; équipe Herdr configurée (backspace-clientrs-PO w3:p1, backspace-clientrs-claude w3:p3, backspace-clientrs-codex w3:p4) ; branche `feat/v1.0.0` créée et poussée sur Gitea (commit 0f71109) ; docs de consolidation produites ; LOT B parité déléguée à Claude (M0-5B) et revue croisée protocole déléguée à Codex (M0-8A), tous deux en cours.
- 2026-12-16 (nuit) : **M0-5B TERMINÉ (Claude, VERDICT COMPLETE)** — 13/13 docs systems LOT B traités + ADR 0002 ; 7 routes REST manquantes détectées (total réel 166, pas 159) → corrigées dans `protocol-rest.md`/`PROTOCOL.md`. **M0-8A (Codex) relancé** : audit précédent incomplet (sans VERDICT, zones NON VÉRIFIABLE) → relance pour décompte routes, WS, JWT, versions. En attente du VERDICT Codex pour valider M0.
- 2026-12-16 (nuit, suite) : **M0-8A TERMINÉ (Codex, VERDICT PROBLEMS)** — audit complet : WS/JWT/auth confirmés (handshake, HS256, Bearer, pas de refresh), 7 routes manquantes confirmées (déjà corrigées), `GET /api/health` correct. Réserves : décompte exhaustif routes (AST) + versions Rust non corrobored par réseau (limite honnête). **M0 VALIDÉ** (`analysis/M0-VALIDATION.md`) — aucune invention protocole. **M0-DESIGN délégué à Claude** (ADRs Phase 2 + `analysis/m0-design.md` conception squelette M0-dev). En attente conception Claude → implémentation Codex.

## M0-dev en cours (implémentation Codex, étapes 2-8)

- **Squelette workspace** (étape 1) : commité `16ec398` — 7 crates vides compilant, Cargo.toml workspace, rust-toolchain.toml, LICENSE.
- **Conception M0-dev** : `analysis/m0-design.md` (405 lignes, Claude, VERDICT COMPLETE) + 6 ADRs (`docs/adr/`).
- **Implémentation suite** (étapes 2-8) : déléguée à Codex, en cours (`working`). Périmètre : protocol (types DTO + tests), secrets (keyring), transport (HTTP + WS), core (Origin), app (CLI + câblage), stubs ui/media. Preuves exigées : build + tests + clippy + fmt.
- **Surveillance** : boucle poll-codex-m0impl-suite.py (120 min max).
- **Points de vigilance** : versions/feature rustls à confirmer (reqwest 0.13, tokio-tungstenite 0.30), ClientKind Desktop/Web à valider utilisateur, pas d'openssl, pas de log de secret.

## M0-dev — progression implémentation

- **Étape 1** (squelette workspace) : ✅ commité `16ec398` — 7 crates vides compilant.
- **Étape 2** (protocol) : ✅ commité `a3de469` — Secret, Snowflake, ErrorCode/ApiErrorBody, User, auth DTO, WS events — **19 tests PASS**.
- **Étape 3** (secrets) : ✅ commité `90ffa53` — API keyring + store mock + tests — **6 tests PASS**.
- **Étape 4** (transport/http) : ✅ commité `8894417` — HttpClient reqwest rustls, Bearer, mapping erreurs Api/RateLimited, wiremock — **5 tests PASS**.
- **Étape 5** (transport/ws) : ✅ commité `9f08a8e` — superviseur WS tokio-tungstenite, handshake auth<10s, heartbeat, reconnexion exponentielle.
- **Étape 6** (core) : ✅ commité `9d6f2c7` — Origin normalisation URL — **7 tests PASS**.
- **Étape 7** (app) : ✅ commité `8f23da6` — CLI clap, config, run (login/register/connect/logout), **7 tests PASS**.
- **Étape 8** (stubs ui/media) : ✅ commité `bfa6431` — crates vides compilant, préparent M1/M3.
- **Corrections audit** : ✅ commité `ab6181c` — corriger 4 points bloquants (tests WS, token suppression, timeout separation, secrets backend) — **51 tests PASS**.

**Stratégie** : micro-tâches par crate + persistance incrémentale + corrections mineures par Hermes pour débloquer (ex. Default pour Secret, Box<Ready> pour clippy).

**Corrections Hermes** :
- Ajout `serde` dans transport/Cargo.toml, bearer_auth dans instance_info
- `CloseCode::Library(4001)` pour tokio-tungstenite (type ambiguë avec `.into()`)
- `Box<Ready>` dans `ServerEvent` pour clippy `large_enum_variant`
- Suppression des `Box::new` redondants dans ws.rs
- Import `CloseCode` depuis `tokio_tungstenite::tungstenite::protocol::frame::coding`
- `type TokenMap` alias dans secrets/store.rs pour clippy `type_complexity`
- Simplification `if` avec blocs identiques dans transport/http.rs (clippy `if_same_then_else`)
- Réécriture `config.rs` et `run.rs` (code minifié, délimiteurs non fermés)
- Tests WS ajoutés (ws_test.rs) : classify_auth_error, WsConfig defaults, ConnState variants
- Token suppression après échec auth WS (delete_token dans run.rs)
- Timeout separation : auth_timeout reste à 10s, timeout_secs contrôle délai global
- Backend secrets : store en mémoire (ADR-0003), limitation documentée

**Audit indépendant M0-dev** : ✅ rapport produit par Claude (`analysis/M0-DEV-AUDIT.md`), verdict FAIL initial avec 4 points bloquants, tous corrigés.

**Validation M0-dev** : ✅ workspace complet (7 crates), 51 tests PASS, clippy sans nouveaux warnings critiques.

## M2 — progression implémentation

- **Sous-etape 2.1** (DM base) : ✅ commité — liste DM, créer 1-on-1/groupe, envoyer/éditer/supprimer msg DM, réactions DM, **11 tests DM PASS, 132 tests workspace PASS**.
- **Sous-etape 2.2** (Invites) : ✅ commité — génération invite code, join par code, public join, join request, lister/décider join-requests, invite preview, parser invite, **19 tests invites PASS, 151 tests workspace PASS**.
- **Sous-etape 2.3** (Membership) : ✅ commité — leave/kick, ban/unban, lister bans, **10 tests membership PASS, 161 tests workspace PASS**.
- **Sous-etape 2.4** (Rôles) : ✅ commité — CRUD rôles, assignation, hiérarchie, overrides, **16 tests rôles PASS, 177 tests workspace PASS**.
- **Sous-etape 2.5** (Uploads tus) : ✅ commité — upload resumable + service fichiers + attachments messages + reprise upload, **17 tests uploads PASS, 194 tests workspace PASS**.

**Stratégie** : micro-tâches par sous-etape + parallélisation Claude/Codex + persistance incrémentale.

**Agents Herdr** :
- Claude (w3:p3) : idle — M2 terminé, prêt pour M3
- Codex (w3:p4) : blocked — besoin déblocage interactif

**Prochaines étapes** :
1. Valider M2 (revue indépendante, commit final M2-VALIDATION)
2. Passer à M3 (Voix/vidéo LiveKit)
3. Débloquer Codex ou assigner tâches M3 à Claude
4. Paralléliser tâches indépendantes
5. Attendre fins avec surveillance native Herdr
6. Vérifier livrables (cargo test, cargo clippy)
7. Committer et pousser
8. Continuer jusqu'à fin M3

**Validation M2** :
- Tous les tests workspace PASS (194 tests)
- Clippy sans nouveaux warnings
- DM fonctionnel
- Invites opérationnels
- Membership opérationnel
- Rôles appliqués
- Uploads tus opérationnels
- Revue indépendante (Claude ou Codex)
- Commit final M2-VALIDATION + push origin
