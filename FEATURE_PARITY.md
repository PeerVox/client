# FEATURE_PARITY — Matrice de parité fonctionnelle

> État d'implémentation réel par domaine : `docs/RELEASE_CHECKLIST.md`. ⏳ **Matrice détaillée en attente de consolidation Phase 1.** Source : `analysis/feature-parity.md` (synthèse des 31 docs `docs/systems/` + décisions + analyse du code). Cette matrice relie chaque fonctionnalité à ses fichiers sources, contrats réseau et dépendances, et fixe la priorité V1.

## Colonnes prévues

| Fonctionnalité | Système source | Contrats réseau | Priorité V1 | Notes |
|---|---|---|---|---|

## Périmètre

- **Client à implémenter** : tout ce que le client fait (UI, protocole, médias, natives).
- **Serveur** : NE PAS réécrire (priorité absolue : le client).
- **Hors périmètre** : à justifier.

Aucune fonctionnalité ne sera déclarée « terminée » sans preuve vérifiable et sans reliage à la source.