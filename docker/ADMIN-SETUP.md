# Docker Setup Instructions - Admin Intervention Required

## Current Status

Docker est installé (version 29.10.1) mais l'utilisateur `ai` n'a pas accès au socket Docker.

**Problème**: Le socket `/var/run/docker.sock` appartient au groupe `docker` (gid 995), mais l'utilisateur `ai` (uid 1001) n'est pas dans ce groupe.

**Groupe docker existant**: Contient uniquement `thelasky` (pas `ai`).

## Required Admin Actions

L'utilisateur doit exécuter ces commandes une fois avec les droits admin :

```bash
# 1. Ajouter l'utilisateur 'ai' au groupe docker
sudo usermod -aG docker ai

# 2. Vérifier que l'utilisateur a été ajouté
groups ai
# Devrait afficher: ai docker

# 3. Se déconnecter et se reconnecter, ou exécuter:
newgrp docker

# 4. Vérifier l'accès Docker
docker ps
# Devrait lister les conteneurs sans erreur de permission
```

## Après l'ajout au groupe docker

Une fois l'accès accordé, vous pourrez :

1. **Construire les images Docker** :
   ```bash
   cd /home/ai/projects/backspace-clientrs/docker
   ./build-images.sh
   ```

2. **Démarrer les environnements de développement** :
   ```bash
   # Pour Claude (frontend, Tauri, tests)
   ./run-container.sh claude

   # Pour Codex (backend Rust, IPC, sécurité)
   ./run-container.sh codex
   ```

## Configuration des conteneurs

Les conteneurs seront configurés avec :
- **Ressources limitées** : 4 CPU max, 8GB RAM max (pour ne pas impacter le LLM local)
- **Caches isolés** : Chaque agent a ses propres caches Cargo/npm dans `.docker-cache/`
- **Pas de mode privilégié** : Sécurité maximale
- **Pas de montage du socket Docker** : Isolation complète
- **Réseau hôte** : Pour accéder aux serveurs de développement (port 1420)

## Vérification post-installation

Après avoir ajouté l'utilisateur au groupe docker, vérifiez :

```bash
# Tester l'accès Docker
docker run --rm hello-world

# Construire les images
cd /home/ai/projects/backspace-clientrs/docker
./build-images.sh

# Démarrer un conteneur de test
./run-container.sh claude
```

## Alternatives si l'ajout au groupe docker échoue

Si pour une raison quelconque l'ajout au groupe docker n'est pas possible :

1. **Utiliser Podman rootless** (si disponible)
2. **Utiliser des conteneurs avec sudo** (moins sécurisé, non recommandé)
3. **Compiler directement sur la VM** (nécessite l'installation des dépendances système)

## Notes de sécurité

- Les conteneurs ne seront PAS privilégiés
- Le socket Docker NE sera PAS monté dans les conteneurs
- Le HOME complet ne sera PAS monté (seuls les caches spécifiques sont montés)
- Aucun conteneur ne pourra modifier l'infrastructure de la VM

## Prochaines étapes

Une fois l'accès Docker accordé :

1. Construire les images de base
2. Tester la compilation du workspace Rust
3. Tester les builds frontend
4. Valider les tests d'intégration
5. Configurer les tests graphiques avec Xvfb
6. Passer aux tâches de développement M1-M5