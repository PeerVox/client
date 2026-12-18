# RC13 — CI cache, assets Windows et état RC12

## Distribution directe (Mission B)

`.gitea/workflows/windows-rc.yml` copie maintenant le PE x64 vers `dist/Backspace-${RELEASE_TAG}-win-x64.exe`. `SHA256SUMS` est calculé directement sur cet exécutable et les deux fichiers sont téléversés à la release. Le corps des notes liste ces mêmes assets et les limitations; l'étape ZIP, son README embarqué et la dépendance système `zip` ont été retirés. Aucun workflow ARM64 n'existe dans `.gitea/workflows/`; le workflow actuel ne produit donc pas encore `win-arm64.exe`. Les archives « Source Code » générées par Gitea ne sont pas modifiées.

Contrôle statique : aucune commande `zip` ni asset `portable.zip` ne reste dans le workflow Windows RC.
Validation de forme : parsing YAML et `bash -n` sur tous les blocs `run` réussis.

## RC12 — intégrité et assets (Mission C)

L'API Gitea anonyme a confirmé la release `v1.0.0-rc.12`. Son ZIP a été téléchargé depuis la release, testé avec `unzip -t`, puis comparé au candidat local `/tmp/rc12x/windows-x64-portable/backspace.exe`.

| Contrôle | Résultat |
|---|---|
| ZIP publié | `backspace-v1.0.0-rc.12-windows-x64-portable.zip`, 7 823 214 octets; archive intègre |
| Exécutable | `windows-x64-portable/backspace.exe`, 18 565 120 octets |
| Format/architecture | PE32+, Windows GUI, x86-64, 9 sections |
| SHA-256 exécutable | `95f7858102d0df5bbb28a2c121c7c42b56c6995b444d8e238b9720a1bf032ef4` |
| Comparaison candidat local | SHA-256 identique à l'exécutable extrait du ZIP publié |
| Exécution minimale | non vérifiée : Wine absent; aucune machine Windows disponible dans cette session |

L'exécutable prêt à téléverser est préparé hors dépôt : `/tmp/Backspace-v1.0.0-rc.12-win-x64.exe` (18 565 120 octets), avec checksum dans `/tmp/Backspace-v1.0.0-rc.12-win-x64.exe.sha256`.

Assets réellement listés par l'API après contrôle :

| Asset | Taille | État |
|---|---:|---|
| `backspace-v1.0.0-rc.12-windows-x64-portable.zip` | 7 823 214 octets | présent, conservé |
| `SHA256SUMS` | 114 octets | présent, conservé |
| `Backspace-v1.0.0-rc.12-win-x64.exe` | — | absent; non téléversé |

**Blocage d'upload :** `GITEA_TOKEN` n'est pas disponible dans l'environnement de cette session. L'API publique permet la lecture de la release, mais pas l'ajout d'asset. Aucun tag, asset existant ou release n'a été modifié. Pour terminer, un opérateur doit téléverser le fichier préparé avec un jeton de dépôt autorisé, puis relire `GET /api/v1/repos/thelasky/backspace-clientrs/releases/tags/v1.0.0-rc.12` et confirmer les trois assets.

## Caches CI (Mission A)

Le workflow utilise `actions/cache@v4.1.0`, version épinglée à l'API cache v1 documentée pour le runner Gitea 2. Les clés distinguent OS, architecture, toolchain Rust et lockfiles; le cache pnpm distingue aussi Node 22 et pnpm 10.34.3. Les chemins sauvegardés sont limités au store pnpm, `~/.cargo/registry`, `~/.cargo/git`, `XWIN_CACHE_DIR` et le répertoire sccache. Aucun `target/`, binaire d'application, asset de release ou secret n'est mis en cache. Les préfixes `restore-keys` autorisent la réutilisation d'entrées de dépendances antérieures dans la même plateforme/toolchain. Le workflow active `RUSTC_WRAPPER=sccache` et limite son cache à 2 Go.

La documentation Gitea indique que chaque runner sert `actions/cache`, stocke les blobs localement (par défaut `~/.cache/actcache`) et évince les entrées expirées; elle précise aussi que le service v1 nécessite une version de `actions/cache` jusqu'à v4.1. Pour des jobs en conteneur isolé, le serveur de cache doit être joignable depuis le réseau du job ([documentation Gitea — cache runner](https://docs.gitea.com/runner/2/cache/)).

| Vérification | Résultat |
|---|---|
| Compatibilité théorique version action / cache v1 | conforme à la documentation Gitea; action fixée à v4.1.0 |
| Runner Alpine avec checkout SSH | le workflow conserve le checkout SSH existant; cache non exécuté sur ce runner dans cette session |
| Persistance entre deux exécutions CI | **non vérifiée empiriquement**; nécessite deux runs du workflow sur `git-runner2` |
| Cache Gitea inaccessible | étapes cache `continue-on-error`; le gate, le build et la publication restent conditionnés par leur réussite propre |
| Limite/politique | sccache plafonné à 2 Go; footprint local observé: Cargo registry 2,0 Go, cargo-xwin 5,9 Go. Prévoir un volume cache runner d'au moins 15 Go, un plafond par dépôt autour de 15 Go et une expiration à 14 jours, puis surveiller l'éviction. Les paramètres exacts doivent être confirmés dans la version de configuration du runner installée; ils ne sont pas configurables par le workflow. |

### Mesure froid/chaud

Aucune mesure comparable de build complet n'a pu être obtenue. Une tentative xwin avec `CARGO_TARGET_DIR` neuf a compilé pendant environ **109 s** puis échoué avant la fin : l'hôte local ne fournit pas `llvm-rc`, `llvm-ar` et `nasm`. Cette durée est un essai à froid incomplet, pas un temps de build réussi. Aucun second run Gitea n'est accessible depuis cette session pour mesurer un build chaud ou tester la survie du cache. Ces chiffres doivent être collectés sur `git-runner2` en comparant le premier run après vidage/clé neuve et le deuxième run avec clés identiques; le workflow publie désormais les hits et statistiques sccache dans le résumé du run.

## Verdict

Mission B réalisée et contrôlée statiquement. L'intégrité du binaire RC12 est confirmée, mais l'upload d'asset est bloqué faute de jeton local. Les caches sont configurés et compatibles selon la documentation du protocole v1; leur persistance, les temps de build froid/chaud et la politique runner restent à valider sur Gitea.

VERDICT: PROBLEMS (asset RC12 non téléversé faute de GITEA_TOKEN; cache non éprouvé sur deux runs Gitea; mesure complète froid/chaud indisponible)
