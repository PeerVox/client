# RC13/14 — CI cache distribué, sccache S3 et preuves

## Correctif du cache sccache (RC)

Le runner ne doit plus installer sccache via APT/APK : la version système observée (0.4.0) n'a pas le backend S3 activé. `.gitea/workflows/windows-rc.yml` installe maintenant le binaire officiel **v0.21.0**, après comparaison du SHA-256 publié et du fichier téléchargé. Pour l'archive Linux x86_64 utilisée par le runner, le digest attendu est `178e37c0b0d48f8f95f72b6ea9e1f2c1327be93822dc98de36d25c851dc65c80`; l'archive a été téléchargée et la vérification locale a renvoyé `OK`. Le Dockerfile `docker/Dockerfile.base` installe la même version, avec digests épinglés pour x86_64 et aarch64. Le binaire de release sccache v0.21.0 est construit avec le jeu de fonctionnalités par défaut incluant S3 ([Cargo.toml v0.21.0](https://github.com/mozilla/sccache/blob/v0.21.0/Cargo.toml)).

Le binaire local affiche `sccache 0.21.0`; `sccache --start-server` et `sccache --show-stats` ont réussi avec le cache disque local et sans credentials. Cela valide le lancement local, **pas** l'accès à Ceph. Le workflow vérifie l'API du bucket avec AWS CLI sans afficher les credentials ni les détails de réponse. Si l'installation, la sonde distante, le démarrage du serveur ou une commande Cargo via sccache échoue, il tente le cache local puis le compilateur direct. Les quality gates conservent leur code de sortie : un défaut réel des tests/Clippy/build reste bloquant, une indisponibilité du cache ne l'est pas. Les stats sont imprimées après les commandes de compilation et dans le résumé.

Le workflow garde `SCCACHE_BUCKET=rust-ci-sccache`, `SCCACHE_ENDPOINT=10.0.45.38:7481`, `SCCACHE_REGION=us-east-1`, `SCCACHE_S3_USE_SSL=false`, `SCCACHE_CACHE_SIZE=2G` et `RUSTC_WRAPPER=sccache` (dans les invocations Cargo gérées par le helper). Les secrets Gitea `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY` sont limités aux étapes de lancement/probe sccache et d'inventaire AWS; ils ne sont pas définis au niveau global du job ni affichés. Pour AWS CLI seulement, l'endpoint utilise `CEPH_ENDPOINT_URL=http://10.0.45.38:7481`. Le format hôte:port pour `SCCACHE_ENDPOINT` et la variable HTTP `SCCACHE_S3_USE_SSL=false` sont ceux documentés par sccache ([guide S3 v0.21.0](https://github.com/mozilla/sccache/blob/v0.21.0/docs/S3.md)).

En mode `workflow_dispatch` cache probe, le workflow chronomètre le build avec wrapper et un build témoin sans cache dans un `CARGO_TARGET_DIR` neuf; l'échec du témoin est consigné sans invalider le build RC déjà réussi. Ces mesures n'ont pas encore été produites par un run distant. La publication RC garde ses garde-fous et le binaire est toujours distribué directement, sans ZIP portable.

## État de vérification distante

Je n'ai pas pu lancer les workflows dans Gitea depuis cette session : `GET /api/v1/repos/thelasky/backspace-clientrs/actions/runs` répond HTTP 401 (`token is required`), `GITEA_TOKEN` est absent localement et aucun outil Gitea connecté n'est disponible. L'utilisateur indique que `AWS_ACCESS_KEY_ID` et `AWS_SECRET_ACCESS_KEY` sont désormais disponibles comme secrets du dépôt; ils ne sont pas présents localement et leurs valeurs n'ont pas été lues ni affichées. Aucun hit réel, partage inter-runner, état de bucket ou temps CI froid/chaud n'est donc revendiqué.

Le workflow expose `workflow_dispatch` en mode `cache_probe=true`, avec un espace `actions/cache` isolé par `cache_probe_key`, un préfixe S3 `build/` froid pour une nouvelle clé, un répertoire disque sccache neuf par exécution, une sélection de label runner et une garde qui saute toute publication. Il compile avec le cache activé, compile ensuite sans wrapper dans une cible Cargo distincte, inventorie en lecture seule les buckets, puis rapporte les hits des caches de dépendances, les compteurs sccache, le nom du runner et les temps. Pour comparer le cache froid puis chaud : choisir une nouvelle clé, lancer une première exécution, puis relancer avec la même clé et un label unique d'un autre runner. La première mesure sans cache peut être coûteuse; si elle échoue, elle est consignée comme indisponible sans annuler le build RC déjà réussi.

La preuve cross-runner reste **à exécuter**. L'API de runs et la liste des labels runners sont protégées; `runner.name` est ajouté au résumé pour pouvoir comparer les deux exécutions. Si les trois runners n'ont pas de labels uniques, l'administrateur doit en fournir un par runner ou épingler temporairement le job à deux labels distincts. Le cache probe a encore besoin du secret SSH existant `DEPLOY_SSH_KEY` pour le checkout.

## Cache des dépendances et outils

`.gitea/workflows/windows-rc.yml` sépare les clés par OS, architecture, distribution/version quand applicable, toolchain Rust, cible et namespace. En mode normal le namespace vaut `release`; en sonde il vaut `probe-<cache_probe_key>`. Les clés de dépendances incluent leurs lockfiles; les clés de système et outils ont une version explicite à incrémenter quand leurs listes changent.

| Cache | Chemin | Clé / source | Limite et remarque |
|---|---|---|---|
| pnpm store | chemin retourné par `pnpm store path` | `frontend/pnpm-lock.yaml`, Node 22, pnpm 10.34.3 | taille observée par Claude : ~270 Mo; `node_modules` exclu |
| Cargo registry + git | `~/.cargo/registry`, `~/.cargo/git` | `Cargo.lock`, `src-tauri/Cargo.lock`, `rust-toolchain.toml` | footprint local observé : ~2 Go |
| SDK xwin | `XWIN_CACHE_DIR=~/.cache/cargo-xwin` | lock Tauri, toolchain, cible MSVC | ~5,9 Go local; ~51 s de téléchargement observés par Claude |
| Outils Cargo CI | `~/.cargo/bin/cargo-xwin`, `cargo-audit` | toolchain et version de workflow | sccache est téléchargé et vérifié à chaque run, pas placé dans ce cache |
| Téléchargements système | `~/.cache/ci-packages` (APK/APT archives, npm/Corepack) | OS, architecture, distribution; version `sysdeps-v1` | aucune taille mesurée; incrémenter `sysdeps-v1` après changement majeur de paquets |
| Cibles Cargo (`target/`, `src-tauri/target/`) | non mises en cache | — | exclues pour ne jamais restaurer ni distribuer un ancien exécutable de release; sccache partage uniquement les résultats de compilation |

Le cache de paquets systèmes utilise un espace dédié; les étapes APK et APT y pointent au lieu de retélécharger systématiquement les archives. Le cache sccache n'est pas limité par `SCCACHE_CACHE_SIZE` quand le backend S3 est actif; ce plafond s'applique au backend disque local seulement. La capacité S3 disponible est le quota partagé communiqué de 50 Gio, avec réplication x2. Définir côté Ceph une expiration de 14 jours pour les deux buckets et l'abandon des multipart incomplets; confirmer que cette règle est déjà appliquée avant de compter sur cette rétention.

## Configuration sccache Ceph RGW

Le workflow configure, sans écrire ni afficher de credential :

```text
SCCACHE_BUCKET=rust-ci-sccache
SCCACHE_ENDPOINT=10.0.45.38:7481
SCCACHE_REGION=us-east-1
SCCACHE_S3_USE_SSL=false
SCCACHE_S3_KEY_PREFIX=backspace-clientrs/cache-probe/<cache_probe_key>/ (probe)
AWS_ACCESS_KEY_ID=<secret Gitea>
AWS_SECRET_ACCESS_KEY=<secret Gitea>
```

La variable sccache supportée pour HTTP est `SCCACHE_S3_USE_SSL=false`; `SCCACHE_NO_SSL` n'est pas le nom de configuration documenté. Le guide sccache liste `SCCACHE_BUCKET`, `SCCACHE_ENDPOINT`, `SCCACHE_REGION`, `SCCACHE_S3_USE_SSL`, le préfixe et les identifiants AWS comme configuration du backend S3 ([configuration sccache](https://github.com/mozilla/sccache/blob/main/docs/Configuration.md), [guide S3](https://github.com/mozilla/sccache/blob/main/docs/S3.md)). Le endpoint HTTP transporte les échanges sans TLS : à réserver au réseau privé de CI, ou remplacer par HTTPS dès que l'endpoint le permet.

Si une clé manque, le workflow écrit uniquement son **nom** dans le résumé et garde sccache en mode local; la compilation et les quality gates continuent. Les deux noms de secrets attendus sont **`AWS_ACCESS_KEY_ID`** et **`AWS_SECRET_ACCESS_KEY`**. Leur présence dans le dépôt est rapportée par l'utilisateur mais n'est pas vérifiable depuis cette session.

## Cache `actions/cache` partagé entre runners

Le bucket d'Actions fourni est `gitea-ci-cache`, configuré par l'utilisateur sur les trois runners. L'API Gitea étant protégée, je n'ai pas pu vérifier les hits ou inspecter les fichiers de configuration effectifs. La documentation runner consultée décrit le stockage S3 partagé sous la section `cache.s3`; les runners partageant les mêmes paramètres utilisent le même cache. La clé de configuration comprend endpoint, region, bucket, prefix et path style; le runner expose aussi `cache.host` pour l'adresse du serveur intégré joignable par les conteneurs de jobs. Ce dernier paramètre n'est pas l'adresse Ceph. Je n'ai trouvé aucune configuration nommée `CACHE_ADHOST`; ne pas la modifier sans vérifier la version et le schéma réellement installés ([configuration runner](https://docs.gitea.com/runner/reference/config-example#cache)).

Contrôle administrateur requis si deux runs n'ont pas de hits : comparer sur chacun des trois runners le bloc `cache.s3` (bucket `gitea-ci-cache`, endpoint `http://10.0.45.38:7481`, region `us-east-1`, même prefix/path style et accès), vérifier que le processus runner relaie vers ce backend plutôt que son cache local, et confirmer l'accès réseau entre job et service cache. Les règles de cycle de vie doivent supprimer les objets expirés et les uploads multipart incomplets.

Forme de configuration runner attendue (sans inclure de secret) :

```yaml
cache:
  s3:
    endpoint: http://10.0.45.38:7481
    region: us-east-1
    bucket: gitea-ci-cache
    prefix: backspace-clientrs-actions/
    path_style: true
    access_key_file: <chemin secret monté>
    secret_key_file: <chemin secret monté>
```

Le `prefix` doit être identique sur les trois runners. L'endpoint Ceph sur IP utilise le style path; vérifier que cela correspond bien aux tests RGW déjà validés. Ce bloc est une vérification d'administration, pas une modification locale de configuration.

## Résultats réels et intégrité RC12 conservée

| Preuve | Résultat actuel |
|---|---|
| Runs Gitea après configuration RC13/14 | indisponibles : API HTTP 401, aucun token local |
| Hits `actions/cache` | non observés sur pipeline réel |
| Réutilisation entre runners distincts | non démontrée |
| Durée CI avec cache / témoin sans cache | non mesurée; les deux chronométrages sont ajoutés au mode cache probe |
| Inventaire S3 des buckets | non réalisé; les étapes sonde l'accès Ceph et listent au plus un objet par bucket sans afficher de clé |
| Tentative xwin locale précédente | environ 109 s puis échec avant fin faute de `llvm-rc`, `llvm-ar`, `nasm`; ce n'est pas une mesure de build froid réussi |
| Build xwin local communiqué par Claude | annoncé OK après mise à jour UI, mais pas une mesure CI ou de cache partagé |

La distribution directe reste en place : aucun ZIP portable n'est créé ou publié; les checksums couvrent l'exécutable. Pour RC12, l'asset ZIP existant reste intact. L'exécutable extrait a été vérifié PE32+ x86-64, 18 565 120 octets, SHA-256 `95f7858102d0df5bbb28a2c121c7c42b56c6995b444d8e238b9720a1bf032ef4`; l'asset additionnel préparé demeure `/tmp/Backspace-v1.0.0-rc.12-win-x64.exe`, non téléversé faute de jeton local. La liste API vérifiée contient encore seulement le ZIP historique et `SHA256SUMS`.

## Validations locales et changements connexes

Parsing YAML et `bash -n` sur les 31 blocs shell : PASS. `git diff --check` : PASS. Le binaire officiel local v0.21.0 a réussi `--start-server`/`--show-stats`; le SHA-256 x86_64 et les sidecars publiés x86_64/aarch64 correspondent aux valeurs épinglées. Le build Docker et sa validation BuildKit n'ont pas pu être lancés, le socket Docker local est inaccessible. Aucun test Gitea/S3 n'a pu être exécuté. Le workflow reste modifié localement et doit être publié par le responsable des commits avant l'exécution des sondes distantes.

## Verdict

Le correctif est en place et validé localement pour le digest, le binaire sccache et le démarrage du backend disque. Aucun run Gitea authentifié n'a été lancé depuis cette session; les hits S3, l'accès effectif à Ceph, le contenu des buckets et les durées sur runner restent à confirmer par un workflow. Aucun succès distant n'est revendiqué. La sonde de cache et ses builds de mesure ne publient pas de release.

VERDICT: PROBLEMS (runs Gitea et accès S3 réels non vérifiés depuis cette session)
