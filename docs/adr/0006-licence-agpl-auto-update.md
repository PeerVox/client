# ADR-0006 — Licence AGPL-3.0 et stratégie d'auto-update

## Statut
Proposé (licence et stratégie à valider par l'utilisateur).

## Contexte
L'upstream est publié sous AGPL-3.0-only ; ROADMAP.md prévoit AGPL-3.0 pour le client. L'upstream expose `sourceCodeUrl` dans `GET /api/instance/info`. Packaging prévu : cargo-dist 0.34.0 ; dépôt principal Gitea.

## Decision
- **Licence : AGPL-3.0-only** (`license = "AGPL-3.0-only"` dans `[workspace.package]`, fichier `LICENSE`). Toute dépendance doit être compatible ; contrôle par `cargo-deny` (liste d'autorisation) en CI. Slint (GPLv3/royalty-free) reste à clarifier.
- **Auto-update : hors M0, V2.** Conception : mise à jour maison, manifeste JSON publié avec chaque release, binaires signés **Ed25519 (minisign)**, clé publique embarquée dans le client, vérification obligatoire avant remplacement, canal stable/beta, retour arrière. Jusqu'en V2, mise à jour manuelle via les artefacts cargo-dist.
- Aucune télémétrie ni vérification de version envoyant des données utilisateur.

## Alternatives écartées
- **MIT/Apache** : incompatible avec une base de code dérivée de protocoles/clients AGPL si du code est repris.
- **Auto-update tiers (Sparkle, Squirrel…)** : dépendances par plateforme, modèle de confiance différent.
- **Pas d'auto-update** : risque de parc obsolète face à un protocole évolutif.

## Conséquences
- (+) Conformité de licence avec l'upstream.
- (−) AGPL impose la publication des sources aux utilisateurs réseau.
- (−) Gestion de la clé de signature (jamais dans le dépôt) à organiser.
- Décision humaine : licence et auto-update (sollicitation prévue en ROADMAP).
