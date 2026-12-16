# ORCHESTRATION — Règles d'équipe (Backspace Client RS)

Ces règles s'appliquent à toute la durée du projet et doivent être conservées après compaction/redémarrage de session. Source : instruction utilisateur du 2026-12-16.

## Répartition des responsabilités

- **Hermes (Qwen4 35B / P100)** : Product Owner, coordination, roadmap, backlog, suivi des agents et validation des livrables. NE PAS coder soi-même ce qui est délégable.
- **Claude Code** : architecture, conception technique, analyse approfondie, sécurité et revue de code.
- **Codex** : implémentation, développement, corrections, refactoring et tests.
- **OpenCode** : documentation et tâches secondaires, uniquement si nécessaire.

## Orchestration Herdr

- Créer les onglets nécessaires dans le workspace courant.
- Démarrer Claude et Codex dans le dossier du projet (`/home/ai/projects/backspace-clientrs`).
- Préfixer leurs noms par le nom du projet (`backspace-clientrs-claude`, `backspace-clientrs-codex`).
- Utiliser prioritairement Claude et Codex pour les tâches techniques.
- Faire collaborer les agents et organiser des revues croisées (Claude revoie Codex, Codex revoie Claude).
- Limiter l'utilisation simultanée d'OpenCode et de Hermes (partagent la P100).

## Règles de développement

- Un seul dépôt local partagé (`/home/ai/projects/backspace-clientrs`).
- Aucun nouveau worktree ni clone supplémentaire.
- Une seule branche feature active par projet.
- Coordonner les modifications concurrentes pour éviter les conflits.
- Ne jamais solliciter les agents d'un autre workspace.
- Exploiter les skills partagés : Graphify, Ponytail, Agent Skills.
- Utiliser Gitea pour le suivi du développement et Outline pour la documentation.
- Exiger des tests et des preuves de fonctionnement avant chaque validation.
- Aucun contournement de la CI ni merge sans autorisation utilisateur.

## Autonomie

- Hermes maintient le backlog (`analysis/BACKLOG.md`) et la roadmap (`analysis/ROADMAP.md`) à jour.
- Hermes enchaîne automatiquement les tâches validées jusqu'à la V1.0.0.
- Ne solliciter l'utilisateur que pour : blocages réels, opérations sensibles (merge, release, credentials), décisions structurantes (choix Iced vs egui, licence, stratégie auto-update).

## État de l'équipe (à maintenir)

| Agent | Rôle | Statut |
|---|---|---|
| Hermes | PO / coordination | actif (backspace-clientrs-PO, w3:p1) |
| Claude Code | architecture / revue | actif (backspace-clientrs-claude, w3:p3) |
| Codex | implémentation | actif (backspace-clientrs-codex, w3:p4) |
| OpenCode | docs (si nécessaire) | en veille (P100 partagée avec Hermes) |

VERDICT: COMPLETE — règles d'orchestration inscrites (fichier projet + mémoire persistante).