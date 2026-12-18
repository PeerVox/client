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

## Environnements Docker de développement

**Autorisation** : Claude et Codex peuvent créer leurs propres environnements de compilation et test via Docker.

**Configuration** :
- Image Docker de développement reproductible basée sur Debian 12
- Deux conteneurs indépendants : `backspace-dev-claude` et `backspace-dev-codex`
- Chaque agent dispose de son environnement de test, répertoires de compilation et caches de dépendances isolés
- Possibilité d'ajouter des dépendances à son environnement
- Compilation et test sans sudo sur la VM

**Contraintes de sécurité** :
- Aucun conteneur privilégié
- Aucun montage du socket Docker dans les conteneurs
- Aucun montage intégral du HOME ou des secrets
- Aucune modification de l'infrastructure existante
- Pas de contournement des permissions des agents
- Resources limitées : 4 CPU max, 8GB RAM max (pour préserver le LLM local)

**Fichiers Docker** (versionnés dans `docker/`) :
- `Dockerfile.base` : Image de base avec Rust, Node.js, Tauri CLI, GTK3, WebKitGTK, D-Bus, Xvfb
- `Dockerfile.claude` : Conteneur Claude (frontend, tests graphiques)
- `Dockerfile.codex` : Conteneur Codex (backend, IPC, sécurité)
- `build-images.sh` : Script de construction des images
- `run-container.sh` : Lanceur de conteneur avec isolation des caches

**Intervention admin requise** : L'utilisateur doit être ajouté au groupe docker une fois (voir `docker/ADMIN-SETUP.md`).

## Organisation Git

- Une seule branche `feat/v1.0.0` active.
- Aucun nouveau worktree Git nécessaire.
- Workspaces Docker indépendants autorisés.
- Périmètres de modification distincts entre agents.
- Copies de travail temporaires autorisées pour les tests.
- Hermes reste seul responsable des commits et push.

## Répartition des tâches

**Claude** :
- Frontend upstream React/Vite
- Intégration Tauri
- Tests graphiques
- Audio, vidéo et partage d'écran
- Compatibilité desktop et mobile

**Codex** :
- Backend Rust/Tauri
- IPC et commandes natives
- Authentification, secrets et keyring
- Sécurité et permissions
- Compilation et packaging
- Tests d'intégration

**Hermes** :
- Orchestration exclusivement via Herdr
- Coordination des interfaces entre les agents
- Maintien de deux tâches actives en parallèle
- Validation et intégration des livrables
- Commits et suivi de la roadmap

## Développement continu

- Dès qu'un agent termine une tâche, attribuer immédiatement une nouvelle tâche indépendante
- Ne pas attendre systématiquement la fin des deux agents
- Ne pas utiliser les sous-agents internes Hermes
- Ne pas répéter les audits déjà réalisés
- Ne pas multiplier les scripts de polling
- Ne pas boucler sur les mêmes erreurs
- Prioriser les implémentations et les tests ciblés

## Ressources

- La VM héberge également le LLM local
- Limiter la consommation CPU et RAM des conteneurs (4 CPU, 8GB RAM max)
- Ne pas utiliser la GPU P100 pour les builds
- Surveiller l'espace disque
- Réutiliser les images Docker et les caches
- Éviter de dupliquer inutilement les dépendances

## Validation

- Utiliser https://backspace-test.thelasky.fr avec les comptes de test Alice et Bob
- Les tests graphiques Linux doivent utiliser une véritable WebView lorsque possible, notamment via Xvfb
- Ne pas considérer les tests Linux comme une validation des fonctionnalités natives Windows, macOS ou mobiles

## Objectif immédiat

1. Créer les environnements Docker
2. Résoudre les blocages de dépendances
3. Compiler réellement Tauri
4. Finaliser M1 et valider le client
5. Préparer une version testable sur le poste Windows
6. Enchaîner automatiquement M2 à M5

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