# BACKLOG — Tâches, dépendances et critères d'acceptation

Chaque tâche a : un responsable, des dépendances, des critères d'acceptation et des tests associés.
Format : `ID | Jalon | Tâche | Responsable | Dépend | Critères d'acceptation | Tests`.

## M0 — Analyse et architecture

| ID | Tâche | Responsable | Dépend | Critères d'acceptation |
|---|---|---|---|---|
| M0-1 | Cartographie Graphify code client | Hermes | — | `analysis/graphify/graph.json` produit, communautés identifiées | ✅ fait |
| M0-2 | Inventaire protocole REST/WS | agent analyse | — | `analysis/protocol-api.md` exhaustif, fichier:ligne | ⏳ |
| M0-3 | Cartographie client web | agent analyse | — | `analysis/web-client.md` | ⏳ |
| M0-4 | Cartographie desktop/Electron | agent analyse | — | `analysis/desktop-native.md` | ⏳ |
| M0-5 | Matrice de parité fonctionnelle | agent analyse | M0-2..4 | `analysis/feature-parity.md` | ⏳ |
| M0-6 | Étude stack Rust | agent recherche | — | `analysis/rust-stack.md` + sources citées | ⏳ |
| M0-7 | Consolidation docs (PROTOCOL/FEATURE_PARITY/ARCHITECTURE) | Hermes | M0-2..6 | docs complètes, ADRs créés | ⬜ |
| M0-8 | Validation M0 | Hermes | M0-7 | revue indépendante, aucune invention protocole | ⬜ |

## M1+ — à remplir après validation M0

_(Le backlog détaillé M1→M10 sera établi après consolidation Phase 1, avec responsables, dépendances et tests.)_