# ADR — Architecture Decision Records

Chaque décision architecturale importante est documentée ici dans un ADR numéroté.

## Index

| ADR | Titre | Statut | Date |
|---|---|---|---|
| [0001](0001-choix-framework-gui.md) | Choix du framework GUI (Iced vs egui) | Proposé | 16/12/2026 |
| [0002](0002-workspace-cargo-modulaire.md) | Cargo workspace modulaire à 7 crates | Proposé | 16/12/2026 |
| [0003](0003-stockage-securise-identifiants.md) | Stockage sécurisé des identifiants | Proposé | 16/12/2026 |
| [0004](0004-async-runtime-reconnexion-ws.md) | Runtime asynchrone, tâches et reconnexion WebSocket | Proposé | 16/12/2026 |
| [0005](0005-multi-instance-origin-aware.md) | Multi-instance origin-aware | Proposé | 16/12/2026 |
| [0006](0006-licence-agpl-auto-update.md) | Licence AGPL-3.0 et stratégie d'auto-update | Proposé | 16/12/2026 |
| [0007](0007-tauri2-et-reutilisation-frontend.md) | Tauri 2 et réutilisation du frontend upstream | Accepté pour la migration M0 | 18/12/2026 |

## Template

```markdown
# ADR-XXXX — Titre

## Statut
Proposé / Accepté / Remplacé par ADR-YYYY

## Contexte
Quel problème, quelles contraintes.

## Decision
Choix retenu et justification.

## Alternatives écartées
Options envisagées et raisons du rejet.

## Conséquences
Impact positif / négatif / risques.
```
