# TESTING — Stratégie de tests et gates qualité

## Gates d'intégration (obligatoires à chaque intégration)

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo audit
cargo build --release
```

Aucun gate ne peut être désactivé pour masquer un problème.

## Types de tests

- **Unitaires** : logique métier, protocole, parsers.
- **Tests de contrats API** : vérifient que les structs Rust sérialisent/désérialisent exactement comme le serveur attend (golden fixtures depuis la source upstream).
- **Tests d'intégration** : contre un véritable serveur Backspace (docker-compose upstream), jamais de mock en production.
- **Tests de non-régression** : parités fonctionnelles documentées dans `FEATURE_PARITY.md`.

## Règles

- Rust stable uniquement.
- Installation et compilation reproductibles.
- Aucun secret dans le dépôt.
- Aucun contournement des vérifications TLS.
- Aucun mock utilisé comme implémentation de production.
- Aucun test désactivé pour masquer un problème.
- Aucun TODO bloquant accepté dans une release.
- Gestion robuste des erreurs et des reconnexions.
- Compatibilité testée avec un véritable serveur Backspace.

## Preuves

Chaque fonctionnalité marquée « terminée » doit être backed by une sortie d'outil réelle (test passé, build réussi, capture vérifiable). Jamais de résultat inventé.