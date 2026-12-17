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

## Surveillance native Herdr (CORRIGÉ 2026-12-16)

**Commandes natives à utiliser exclusivement :**
- `herdr agent prompt <pane> <texte>` : envoie un prompt à un agent.
- `herdr agent get <pane>` : récupère le statut courant d'un agent (agent_status, terminal_title, cwd, completion_seq).
- `herdr agent list` : liste tous les agents avec leurs statuts.

**Règles de surveillance :**
1. **Détecter idle, done, blocked** : ces trois états sont terminaux. `working` est le seul état actif. `blocked` nécessite approbation.
2. **Pas de polling manuel** : ne jamais utiliser de boucles `sleep` manuelles. Utiliser les scripts de surveillance qui vérifient l'état réel.
3. **Vérification livrable** : dès qu'un agent termine (idle/done), vérifier les fichiers attendus avant de valider.
4. **Enchaînement automatique** : si l'agent termine avec succès, enchaîner la tâche suivante sans intervention utilisateur.
5. **Timeout → vérification état réel** : en cas de timeout, vérifier le statut réel avec `herdr agent get` avant toute relance. Ne pas relancer aveuglément.
6. **Gestion des états** :
   - `idle` : agent terminé, prêt pour nouveau prompt
   - `working` : agent en cours de traitement
   - `blocked` : agent en attente d'approbation utilisateur
   - `done` : agent a terminé avec succès (rare, idle est plus courant)
   - `gone` : pane perdue, recréation requise

**Scripts de référence :**
- `/home/ai/.hermes/cache/scratch/herdr-surveillance.py` : surveillance native d'un agent avec détection idle/done/blocked.
- `/home/ai/.hermes/cache/scratch/orchestrate.py` : orchestration avec envoi prompt et surveillance native.

**Exemple d'utilisation :**
```bash
# Surveillance d'un agent (timeout 120 min par défaut)
python3 /home/ai/.hermes/cache/scratch/herdr-surveillance.py w3:p4 120

# Orchestration d'une étape (prompt + surveillance)
python3 /home/ai/.hermes/cache/scratch/orchestrate.py etape6 /home/ai/.hermes/cache/scratch/prompt-etape6-core.txt w3:p4 120
```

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
- **Réattribution des tâches bloquées par permissions** : lorsqu'un agent est bloqué par ses permissions, réattribuer la tâche à un agent disposant des autorisations nécessaires, sans contourner les restrictions.
- **Stratégie après deux tentatives** : après deux tentatives infructueuses équivalentes, changer de stratégie, déléguer ou signaler le blocage. Ne jamais répéter indéfiniment une recherche.
- **Délégation exclusive via Herdr** : Hermes ne délègue PAS via ses sous-agents internes. Hermes délègue exclusivement via Herdr aux sessions Claude Code et Codex déjà ouvertes dans le workspace. Maximum deux développeurs actifs simultanément (Claude et Codex).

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