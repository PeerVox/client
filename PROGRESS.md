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

- `PROTOCOL.md`, `FEATURE_PARITY.md`, `ARCHITECTURE.md`, `BACKLOG.md`, `ROADMAP.md` — à produire.

## Blocages / risques

- **Fournisseur instable** : fenêtres d'indisponibilité (~20 min) tuant les agents en vol — 7 échecs cumulés (protocole, desktop ×2, parité ×4). Mitigation : tâches en lots + écriture incrémentale. **Bascule en direct décidée** pour les chantiers desktop (terminés). Si nouvelle vague d'échecs, les chantiers restants basculeront aussi en direct.
- `AGENTS.md` : écriture bloquée par protection de fichier (approbation utilisateur requise).
- 33 fichiers `.sql` non extraits par Graphify (tree_sitter_sql manquant) — non bloquant pour la cartographie client.

## Journal

- 2026-12-15 : initialisation dépôt, clone upstream, installation Rust, lancement Phase 1.
- 2026-12-16 : Graphify terminé ; desktop basculé en direct et TERMINÉ (desktop-native.md, desktop-packaging.md) ; protocole découpé en 3 lots, parité en 3 lots (A1/A2/B) relancés ; stack Rust et web en cours.