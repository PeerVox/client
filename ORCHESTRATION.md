# ORCHESTRATION — Règles d'équipe (Backspace Client RS)

Ces règles s'appliquent à toute la durée du projet et doivent être conservées après compaction/redémarrage de session. Source : instruction utilisateur du 2026-12-16.

## Répartition des responsabilités

Hermes est définitivement retiré de cette architecture. OpenCode le remplace comme coordinateur.

- **Superviseur Python/systemd** : ordonnanceur durable, stockage SQLite, reprise et verrou de projet, synchronisation Gitea/upstream, dispatch Herdr et checkpoints. Aucun Hermes.
- **OpenCode (Qwen4 35B via LiteLLM)** : Product Owner, décompose/priorise le travail et revoit l'intégration. L'inférence reste un service externe; l'ordonnanceur persiste ses sessions et ses résultats.
- **Claude Code** : frontend upstream React/Vite, intégration graphique Tauri, UX desktop et mobile, audio/vidéo/partage d'écran, tests graphiques et fonctionnels.
- **Codex** : backend Rust et Tauri, IPC et intégration native, protocole/WebSocket/transport, authentification, secrets et keyring (exclusif), sécurité, permissions, capabilities, compilation et packaging.

## Orchestration Herdr

- Le superviseur Herdr observe les agents et envoie les tâches aux panes de travail dédiées.
- Les agents Herdr travaillent dans le répertoire partagé du projet (`/home/ai/projects/backspace-clientrs`), sur la branche commune `feat/v1.0.0`. **Aucun worktree Git** (règle globale AGENTS.md : worktrees strictement interdits, un seul clone, fichiers ownership explicites, éditions parallèles seulement sur fichiers disjoints, fichiers partagés édités en série).
- Les délégations, branches, résultats, checkpoints et états CI sont persistés en SQLite avant les opérations externes.
- OpenCode fournit la priorisation et la revue; les tâches déclarées bloquées n'empêchent pas l'autre rôle d'avancer.
- Après une interruption, le superviseur réconcilie l'agent Herdr par son nom/pane avant toute nouvelle soumission.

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

- Branche d'intégration : `feat/v1.0.0`, partagée par tous les agents dans le clone principal (pas de worktree).
- Ownership de fichiers explicite avant toute édition ; éditions parallèles uniquement sur fichiers disjoints ; fichiers partagés édités en série.
- OpenCode reste seul responsable des commits, pushes et tags ; le merge/intégration se fait par passage séquentiel quand le clone principal est propre et sur la branche attendue.
- Les conflits conservent les branches et checkpoints; aucun push/tag stable n'est réalisé par le superviseur.
- La pré-release passe par Gitea Actions et doit recevoir un retour utilisateur avant toute progression qui l'exige.

## Vérifications et pipeline — règle permanente (2026-12-20)

Décision utilisateur non négociable : **le pipeline de build ne tourne QUE sur le
push d'un tag `v*`**. Aucun build sur push de branche ni en lancement manuel →
**un seul build par RC**. Les fichiers produits sont des artefacts du run Gitea
(rétention 14 jours), sans release Gitea. OpenCode reste seul responsable des
commits, push et tags.

### Répartition des vérifications

| Étape | Qui | Commandes | Preuve exigée | Bloquant ? |
|---|---|---|---|---|
| Livraison agent frontend | Claude | `npx tsc --noEmit` ; vitest **ciblé** sur les fichiers touchés ; `pnpm build` | Sorties réelles collées (exit codes, comptes de tests) | Oui |
| Livraison frontend — cas lourd | Claude | vitest **complet** (`npx vitest run`) | Compte fichiers/tests réel | Oui si >1 fichier touché, ou changement de `tauriBridge`/stores/protocole (coût ~250 s) |
| Livraison agent Rust | Codex | `cargo fmt --check` ; `cargo check --locked` ; `cargo clippy --lib -- -D warnings` ; `cargo test --workspace` si une crate du workspace est touchée | Sorties réelles collées (exit 0) | Oui pour fmt/check/clippy |
| Tests du crate `src-tauri` | Codex | `cargo test --manifest-path src-tauri/Cargo.toml` | **Impossible sur l'hôte** : GTK/GIO/WebKit absents → preuve limitée à check/clippy/fmt, à signaler explicitement | Non (blocage environnemental documenté) |
| Intégration avant commit | OpenCode | Socle : `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` + frontend `tsc --noEmit` et vitest ciblé | Exit codes réels de chaque gate | Oui |
| Audit dépendances | OpenCode | `cargo audit` | Sortie réelle (advisories + warnings autorisés) | Oui **à la pose d'un tag RC** ; aussi à chaque changement de `Cargo.lock` |
| Commit documentation seule | OpenCode | Aucune gate (workflow `paths-ignore: **.md`, `analysis/**`, `docs/**`) | — | Non |
| Build release | Pipeline (tag) | `tauri build` produit les bundles release (DEB/RPM/AppImage, EXE, NSIS) | Artefacts du run + `file`/architecture vérifiés | Oui pour le jalon |

### Ce que le pipeline garantit / ne garantit pas

**Garantit** (job `linux-x64`, ~11 min) : `cargo fmt --check` (workspace + src-tauri),
`cargo metadata --locked` (deux manifests), `pnpm vitest run` + `pnpm build`,
`cargo test` (workspace + src-tauri), `cargo clippy -D warnings` (workspace + src-tauri),
puis DEB/RPM/AppImage. Jobs `windows-x64-portable` (~4 min, cargo-xwin) et
`windows-nsis-x64` (~4-7 min, Debian 13).

**Ne garantit pas** : aucun test runtime réel Windows/Linux/macOS (WebView2, audio,
ICE/TURN, caméra, partage d'écran) ; **pas de `cargo audit`** ; pas de signature macOS.
Contrainte Gitea 1.27.3 : jamais de `needs:` ni `concurrency:` au niveau workflow →
un échec des quality gates **n'empêche pas** la production des EXE ; il faut lire le
statut du job `linux-x64` avant d'utiliser un artefact.

### Critères pour poser un tag RC

1. Socle d'intégration vert localement (fmt, check, clippy, `cargo test --workspace`, `tsc`, vitest).
2. `cargo audit` vert ou advisories explicitement autorisées et documentées.
3. Jalon fonctionnel validé (pas de feature « terminée » sans preuve de fonctionnement).
4. Numérotation `v1.0.0-rc.N` **strictement croissante** ; dernier tag posé = `v1.0.0-rc.15` → suivant `v1.0.0-rc.16`.
5. Interdiction de déplacer, réutiliser ou force-pusher un tag existant.
6. **Un tag = un build** : ne jamais taguer pour « essayer » un pipeline.

### Justification (coût vs risque)

- Gates Rust workspace mesurées rapides sur l'hôte (fmt <1 s, check ~3,5 s, clippy ~1,3 s, `cargo test --workspace` vert, 18 suites) → socle complet à chaque intégration sans coût de runners.
- Vitest complet (~250 s) réservé aux changements lourds : ciblé suffit pour un fichier isolé, le risque de régression croisée est couvert par le pipeline au tag.
- `cargo audit` déplacé du « chaque intégration » au tag RC + changements de `Cargo.lock` : il nécessite le réseau et ne détecte rien sur un commit de code pur ; le risque résiduel est faible car les lock changes sont rares.
- `cargo build --release` local abandonné au profit du pipeline : compilation release complète = minutes CPU, redondante avec `tauri build` au tag.
- Un seul build par RC : 3 runners partagés et ~11+4+7 min par build → le tag évite les builds gaspillés sur chaque commit.

### Décisions utilisateur (accord du 2026-12-20, appliquées)

1. **Déclencheur du workflow** : accordé — `rc-matrix.yml` déclenche désormais **uniquement sur `push: tags: 'v*'`** (push de branche et `workflow_dispatch` supprimés). Un tag = un build.
2. **`cargo audit` au job `linux-x64`** : accordé — étape « Cargo audit gate » ajoutée (installation `cargo install cargo-audit --locked` si absent, puis `cargo audit` ; exit non nul = gate bloquant pour le job).
3. **`cargo build --release` à chaque intégration** : abandonné au profit du pipeline au tag (voir justification). Relâchement de barme qualité signalé, pas pris unilatéralement.
4. **Variables runner Gitea** : aucune — les workflows utilisent `runs-on: ubuntu-latest` codé en dur, aucune variable repo n'est référencée (vérifié par grep sur `.gitea/workflows/`). Rien à définir côté utilisateur.

## Distribution des RC — règle permanente (2026-12-18)

- **Aucune archive ZIP/TAR.GZ pour les exécutables portables.** Les releases
  publient directement les exécutables : `Backspace-v1.0.0-rc.N-win-x64.exe`
  et `Backspace-v1.0.0-rc.N-win-arm64.exe`.
- Checksums SHA-256 calculés sur les exécutables distribués (pas sur des archives).
- Le template des notes de release liste les exécutables + checksums, jamais
  d'archives d'exécutables.
- Les archives automatiques « Source Code » de Gitea (ZIP/TAR.GZ) ne sont pas
  concernées : elles restent.
- OpenCode vérifie l'application de cette règle à chaque prochaine release
  (liste des assets réellement publiés via l'API Gitea) avant de valider le jalon.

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

**OpenCode** :
- Orchestration exclusivement via Herdr
- Coordination des interfaces entre les agents
- Maintien de deux tâches actives en parallèle
- Validation et intégration des livrables
- Commits et suivi de la roadmap

## Distribution multiplateforme des RC — règle permanente (2026-12-19)

À partir de la prochaine RC, matrice complète selon `analysis/M5-DISTRIBUTION-MATRIX.md` :
- **Windows** : EXE portable x64 et ARM64 + installateur NSIS x64 (ARM64 à vérifier, support limité). Aucun ZIP portable.
- **Linux** : DEB/RPM/AppImage amd64 et arm64, intégration bureau (icônes, menus, dépendances déclarées).
- **macOS** : DMG Intel et Apple Silicon ; signature/notarisation si certificats disponibles ; **non bloquant** — Windows et Linux publient sans macOS.
- **Publication** : une seule pré-release Gitea, artefacts directs, SHA256SUMS, vérification des architectures, métadonnées updater Tauri préparées. Aucun package déclaré fonctionnel sans test réel.
- **CI/CD** : builds parallélisés, caches Ceph S3 distribués réutilisés, dépendances cachables auditées (Cargo, pnpm, npm, SDK xwin, outils), images Docker de build précompilées, caches séparés par OS/arch/toolchain, hits et durées mesurés.
- **Répartition** : Claude = compatibilité fonctionnelle/graphique ; Codex = pipelines/packaging/distribution ; OpenCode = intégration/coordination/validation.

## Développement continu

- Dès qu'un agent termine une tâche, attribuer immédiatement une nouvelle tâche indépendante
- Ne pas attendre systématiquement la fin des deux agents
- Ne pas utiliser les sous-agents internes OpenCode
- Ne pas répéter les audits déjà réalisés
- Ne pas multiplier les scripts de polling
- Ne pas boucler sur les mêmes erreurs
- Prioriser les implémentations et les tests ciblés

## Règles permanentes d'orchestration (2026-12-19)

1. **Interdiction des `sleep` supérieurs à 10 secondes.** Aucune attente passive ; toute surveillance par événements.
2. **Privilégier les événements de fin de tâche Herdr** (completion notifications) plutôt que le polling.
3. **Vérifier l'état réel des agents après chaque délégation** (`herdr agent get` / `herdr agent list`), jamais supposer l'état.
4. **Dès qu'un agent termine, vérifier les fichiers et contrôles, puis intégrer séquentiellement si le clone principal est propre; attribuer ensuite une tâche indépendante.**
5. **Claude et Codex doivent travailler simultanément** ; aucun des deux ne reste idle alors que des tâches backlog sont disponibles.
6. **Pendant le travail des agents, OpenCode réalise ses propres tâches** : intégration, validation des livrables, suivi CI/CD, documentation.
7. **Ne jamais attendre inutilement lorsqu'une tâche est disponible.**
8. **Ne jamais boucler sur un blocage identique** : après deux échecs consécutifs sur la même cause, changer d'approche ou escalader à l'utilisateur.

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

1. Résoudre le blocage de compilation Tauri (GTK absent sur l'hôte) : cross-compilation Windows via cargo-xwin pour la cible prioritaire ; environnements Docker (infra committed 79f62b9) pour les tests Linux GUI quand l'accès docker sera accordé
2. Finaliser M1 : frontend upstream + backend Rust compilés ensemble
3. Produire une version desktop Windows réellement utilisable
4. Enchaîner automatiquement M2 (parité fonctionnelle), M3 (mobile), M4 (tests/sécurité), M5 (packaging/CI/CD, V1.0.0)

## Autonomie

- OpenCode maintient le backlog (`analysis/BACKLOG.md`) et la roadmap (`analysis/ROADMAP.md`) à jour.
- OpenCode enchaîne automatiquement les tâches validées jusqu'à la V1.0.0.
- `backspace-supervisor.service` (service systemd utilisateur) maintient cette boucle même sans session OpenCode attachée; données sous `~/.local/state/backspace-supervisor/`.
- Commandes opérateur : `backspace-supervisor status|pause|resume|stop|feedback` (voir `tools/backspace-supervisor/README.md`).
- Ne solliciter l'utilisateur que pour : blocages réels, opérations sensibles (merge, release, credentials), décisions structurantes (choix Iced vs egui, licence, stratégie auto-update).

## État de l'équipe (à maintenir)

| Agent | Rôle | Statut |
|---|---|---|
| OpenCode | Coordinateur technique / Git / roadmap | actif (w3:p1) |
| Claude Code | frontend upstream / intégration graphique Tauri / UX | actif (backspace-clientrs-claude, w3:p3) |
| Codex | backend Rust/Tauri / IPC / protocoles / secrets / compilation | actif (backspace-clientrs-codex, w3:p4) |

VERDICT: COMPLETE — règles d'orchestration inscrites (fichier projet + mémoire persistante).
