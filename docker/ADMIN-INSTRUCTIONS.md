# Instructions d'administration - Accès Docker

## Situation actuelle

Docker est installé (version 29.10.1) mais l'utilisateur `ai` n'a pas accès au socket Docker.

**Diagnostic** :
- Socket Docker : `/var/run/docker.sock` (root:docker, permissions rw-rw----)
- Groupe docker : existe (gid 995), contient uniquement `thelasky`
- Utilisateur `ai` : uid 1001, gid 1001, **pas dans le groupe docker**

## Action requise (une seule fois)

Exécutez ces commandes avec les droits admin :

```bash
# 1. Ajouter l'utilisateur 'ai' au groupe docker
sudo usermod -aG docker ai

# 2. Vérifier l'ajout
groups ai
# Devrait afficher : ai docker (ou inclure docker dans la liste)

# 3. Rafraîchir le groupe dans la session courante
newgrp docker

# 4. Tester l'accès Docker
docker ps
# Devrait afficher la liste des conteneurs sans erreur
```

## Après l'ajout au groupe

Une fois l'accès accordé, je pourrai :

1. **Construire les images Docker** :
   ```bash
   cd /home/ai/projects/backspace-clientrs/docker
   ./build-images.sh
   ```

2. **Démarrer les environnements de développement** :
   ```bash
   # Claude (frontend, Tauri, tests graphiques)
   ./run-container.sh claude

   # Codex (backend Rust, IPC, sécurité)
   ./run-container.sh codex
   ```

## Configuration des conteneurs

- **Ressources** : 4 CPU max, 8GB RAM max (préserve le LLM local)
- **Caches isolés** : Chaque agent a ses propres caches dans `.docker-cache/`
- **Sécurité** : Pas de mode privilégié, pas de socket Docker monté
- **Réseau** : Hôte (pour accès aux serveurs de dev, port 1420)

## Alternatives si l'ajout échoue

Si l'ajout au groupe docker n'est pas possible :

1. **Podman rootless** (si disponible sur la VM)
2. **Compilation directe sur la VM** (nécessite installation des dépendances système)
3. **Conteneurs avec sudo** (non recommandé, moins sécurisé)

## Prochaines étapes

Une fois l'accès Docker accordé :

1. Construire les images de base
2. Tester la compilation du workspace Rust dans les conteneurs
3. Tester les builds frontend
4. Valider les tests d'intégration
5. Configurer les tests graphiques avec Xvfb
6. Démarrer les tâches de développement M1-M5

## Note importante

Ces instructions sont à exécuter **une seule fois**. Après l'ajout au groupe docker, l'utilisateur aura un accès permanent aux conteneurs sans intervention admin supplémentaire.