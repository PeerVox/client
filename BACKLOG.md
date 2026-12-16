# BACKLOG — Tâches, dépendances et critères d'acceptation

Chaque tâche a : un responsable, des dépendances, des critères d'acceptation et des tests associés.
Format : `ID | Jalon | Tâche | Responsable | Dépend | Critères d'acceptation | Tests`.

## M0 — Analyse et architecture

| ID | Tâche | Responsable | Dépend | Critères d'acceptation |
|---|---|---|---|---|
| M0-1 | Cartographie Graphify code client | Hermes | — | `analysis/graphify/graph.json` produit, communautés identifiées | ✅ fait |
| M0-2 | Inventaire protocole REST/WS | Hermes (script + direct) | — | `analysis/protocol-rest.md` (159 routes) + `protocol-ws.md` + `protocol-auth.md` | ✅ fait |
| M0-3 | Cartographie client web | Hermes (direct) | — | `analysis/web-client.md` | ✅ fait |
| M0-4 | Cartographie desktop/Electron | Hermes (direct) | — | `analysis/desktop-native.md` + `desktop-packaging.md` | ✅ fait |
| M0-5 | Matrice de parité fonctionnelle | Hermes + Claude (LOT B) | M0-2..4 | `analysis/feature-parity.md` + `feature-parity-partB.md` | 🟡 LOT B en cours |
| M0-6 | Étude stack Rust | agent analyse | — | `analysis/rust-stack.md` + sources citées | ✅ fait |
| M0-7 | Consolidation docs (PROTOCOL/FEATURE_PARITY/ARCHITECTURE/BACKLOG/ROADMAP) | Hermes | M0-2..6 | docs complètes dans `analysis/` | ✅ fait |
| M0-8 | Validation M0 (revue croisée Codex + Hermes) | Hermes + Codex | M0-5, M0-7 | `analysis/review-protocol.md`, aucune invention protocole | ✅ fait (M0 VALIDÉ — `analysis/M0-VALIDATION.md`) |

## M1+ — à remplir après validation M0

_(Le backlog détaillé M1→M10 sera établi après consolidation Phase 1, avec responsables, dépendances et tests.)_