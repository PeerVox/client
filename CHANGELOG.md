# Changelog

Toutes les modifications notables de ce projet sont documentées dans ce fichier.
Format inspiré de Keep a Changelog + Semantic Versioning.

## [Non publié]

### Ajouté (jalons M3 → M6, état au 17/12/2026)
- Couches protocole, transport et stores : voix/LiveKit, appels DM, social, présence, recherche, sons/notifications, embeds, fédération (registre, peering, epoch, disposition LWW, explore/annuaire), administration, erreurs localisées fr/en.
- Packaging cargo-dist 0.34.0 (4 cibles, SHA-256), logique de comparaison de versions.
- `backspace --version`, guides d'installation et d'utilisation, état des critères V1.0.0 (`docs/RELEASE_CHECKLIST.md`).
- Limites : interface minimale, aucun test contre un serveur réel, binaires non signés, pas de mise à jour automatique.

### Ajouté
- Initialisation du dépôt (squelette documentaire, référence upstream `c3290e3c…`).
- Cartographie Graphify du code client upstream (Phase 1).