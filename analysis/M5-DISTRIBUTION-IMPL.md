# M5 — Implémentation de la distribution multiplateforme

Date : 19 décembre 2026. Workflows : `.gitea/workflows/rc-matrix.yml` (distribution unique) et `.gitea/workflows/windows-rc.yml` (sonde manuelle de cache uniquement).

## Décisions de périmètre

- **macOS suspendu** : aucun job DMG, signature ou notarisation n'est ajouté. La présence de l'icône `.icns` dans la configuration ne signifie pas qu'un package macOS est produit.
- **Windows** : publication des exécutables portables directement, sans ZIP. Le job x64 produit le PE via `cargo-xwin`; un job NSIS x64 natif produit `Backspace-v1.0.0-rc.N-win-x64-setup.exe`. L'installation est configurée en `currentUser`, avec entrée menu Démarrer et bootstrapper WebView2 silencieux. L'NSIS ARM64 est une tentative facultative; elle n'est jamais présentée comme prise en charge garantie.
- **Linux** : la matrice prévoit DEB, RPM et AppImage pour x64, et les mêmes formats sur ARM64 si un runner natif est fourni. Le packaging Linux x64 est conditionné à `LINUX_X64_RUNNER_LABEL`; l'ancien `ubuntu-latest` peut être Alpine et ne convient pas à ce bundling.
- La pré-release est créée par un seul job de publication après réussite des gates et des builds Linux x64, Windows portable x64 et NSIS x64. Un groupe de concurrence est commun au même tag entre déclenchement tag et déclenchement manuel. Le workflow vérifie avant le build que la release n'existe pas, puis revérifie avant création. Il ne supprime ni ne remplace une release existante; en cas de course, une seule création API peut réussir et l'autre échoue avant l'upload.
- `windows-rc.yml` n'a plus de déclencheur tag et son job n'est admissible qu'en `workflow_dispatch` avec `cache_probe=true`; il ne publie pas. Il n'y a donc pas deux workflows déclenchés par le même tag.

## Contenu livré par la matrice

- Fichiers directs : `Backspace-v1.0.0-rc.N-win-x64.exe`, `Backspace-v1.0.0-rc.N-win-x64-setup.exe`, `Backspace-v1.0.0-rc.N-linux-x64.deb`, `.rpm`, `.AppImage`, puis équivalents ARM64 lorsque les jobs optionnels réussissent. Pas d'archive ZIP portable. Les archives source générées par Gitea ne sont pas modifiées.
- `SHA256SUMS` est calculé sur les fichiers distribués et les métadonnées updater présentes. Le job de publication inspecte le format/architecture PE, DEB, RPM et AppImage avant l'upload.
- Les notes de pré-release incluent le SHA réellement compilé, les changements, les plateformes absentes et l'avertissement qu'un artefact construit n'est pas déclaré fonctionnel sans test sur le système cible.
- `latest.json` et les signatures Tauri ne sont préparés que si les clés et les deux artefacts x64 requis existent. Le client ne possède pas encore de consommateur updater intégré : ce n'est pas une mise à jour automatique fonctionnelle.

## Configuration Tauri et Linux

`src-tauri/tauri.conf.json` définit les icônes PNG/ICO/ICNS explicites, la version de configuration `1.0.0-rc.0` comme valeur locale de développement (la CI remplace cette valeur par celle du tag), `app.windows[0].minWidth=768`, le bundle DEB/RPM/AppImage, le template `.desktop`, et le mode NSIS par utilisateur. `bundleMediaFramework=true` est activé pour l'AppImage.

Les noms de dépendances runtime déclarés sont :

- Debian : `libwebkit2gtk-4.1-0`, `libgtk-3-0`; recommandations GStreamer good/bad/libav/PipeWire et `xdg-desktop-portal`.
- Fedora/RPM : `webkit2gtk4.1`, `gtk3`; recommandations GStreamer good/bad-free/libav/PipeWire et `xdg-desktop-portal`.

Vérification des noms : les pages de paquets Debian Bookworm confirment `gstreamer1.0-libav`, `gstreamer1.0-plugins-good`, `gstreamer1.0-pipewire` et `xdg-desktop-portal` ([libav](https://packages.debian.org/bookworm/gstreamer1.0-libav), [PipeWire](https://packages.debian.org/bookworm/gstreamer1.0-pipewire), [portail](https://packages.debian.org/bookworm/xdg-desktop-portal)). Fedora publie les noms RPM `gstreamer1-plugins-bad-free`, `gstreamer1-plugin-libav`, `pipewire-gstreamer` et `xdg-desktop-portal` ([bad-free](https://packages.fedoraproject.org/pkgs/gstreamer1-plugins-bad-free/gstreamer1-plugins-bad-free/), [libav](https://packages.fedoraproject.org/pkgs/gstreamer1-plugin-libav/gstreamer1-plugin-libav/), [PipeWire](https://packages.fedoraproject.org/pkgs/pipewire/pipewire-gstreamer/), [portail](https://packages.fedoraproject.org/pkgs/xdg-desktop-portal/xdg-desktop-portal/)). Cela confirme les noms disponibles, pas le fonctionnement multimédia de l'application ni leur présence sur toutes les distributions.

Les icônes dérivées du PNG existant ont été générées avec Tauri CLI. Le menu `.desktop`, les associations MIME et le rendu de l'icône restent à inspecter sur un bureau Linux réel.

## Runners et variables requis

Les variables suivantes doivent être définies dans le dépôt Gitea avant une publication complète :

| Variable | Valeur/runner attendu | Rôle |
|---|---|---|
| `LINUX_X64_RUNNER_LABEL` | `linux-x64-debian12` (Debian/Ubuntu x64 avec sudo) | Tests Rust/Clippy/fmt, tests Vitest, DEB/RPM/AppImage x64 et publication |
| `WINDOWS_X64_RUNNER_LABEL` | `windows-x64` (Windows x64 natif, Rust MSVC, Node 22/pnpm, Git Bash et `makensis`) | Véritable installateur NSIS x64 |
| `WINDOWS_CROSS_RUNNER_LABEL` | `ubuntu-latest` existant, Linux x64 avec `apk` ou `apt`, Clang/LLD/CMake | EXE portable via xwin |
| `LINUX_ARM64_RUNNER_LABEL` | `linux-arm64-debian12` (facultatif, natif) | DEB/RPM/AppImage ARM64 |
| `WINDOWS_ARM64_RUNNER_LABEL` | runner Windows ARM64 natif (facultatif) | Essai NSIS ARM64 non garanti |

Le runner Linux x64 existant est décrit comme potentiellement Alpine; le workflow ignore donc le packaging Linux tant que son label compatible n'est pas configuré. Le runner Windows NSIS x64 n'est pas démontré disponible dans cette VM. Tant que les deux labels requis ne sont pas fournis, le job de publication reste volontairement inéligible.

Secrets requis : `DEPLOY_SSH_KEY` (checkout SSH), `GITEA_TOKEN` (API de release; sinon `github.token` doit avoir accès), et pour updater uniquement `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` avec la variable `TAURI_UPDATER_PUBLIC_KEY`. Les secrets AWS pour sccache doivent être `AWS_ACCESS_KEY_ID` et `AWS_SECRET_ACCESS_KEY`; ils ne sont ni mis en cache ni affichés.

## Caches et mesure froid/chaud

- `actions/cache` conserve le store pnpm, Cargo registry/git, outils cargo et SDK xwin selon le job. Les clés distinguent OS, architecture, canal Rust et hashes des lockfiles/toolchain. Aucun `target/`, binaire compilé ou secret n'est placé dans le cache Actions.
- sccache v0.21.0 vérifié par SHA-256 utilise le bucket Ceph `rust-ci-sccache`, avec préfixes séparés par OS/architecture et lockfiles; le wrapper retombe sur le cache local puis sur Cargo direct si le backend distant échoue.
- Les résumés de job exposent `actions/cache` hit/miss, temps écoulé de compilation et stats sccache. Pour comparer à froid/chaud sans publier : lancer deux `workflow_dispatch` avec `cache_probe=true` et le même `cache_probe_key`, d'abord sur un namespace neuf puis en répétant la même clé.
- **Aucune exécution Gitea n'a été lancée depuis cette passe** : aucun hit Ceph, durée froide/chaude ni partage inter-runner n'est attesté. La configuration seule n'est pas une preuve de cache opérationnel.

## Validations réellement effectuées ici

- `python3` / PyYAML et `bash -n` sur les blocs shell : les deux fichiers workflow se chargent et leurs blocs Bash se parsèment (8 jobs dans la matrice, 1 job historique). Le `known_hosts` SSH utilisé a correspondu à la clé Ed25519 obtenue par `ssh-keyscan`.
- `python3 json.loads` : `src-tauri/tauri.conf.json` est un JSON valide; les clés icône, NSIS, dépendances Linux et AppImage ont été lues.
- `bash -n scripts/ci-install-sccache.sh scripts/ci-sccache-start.sh scripts/ci-cargo-sccache-fallback.sh` : succès.
- `CARGO_BUILD_JOBS=4 cargo check --manifest-path src-tauri/Cargo.toml` : succès local (dev profile).
- Tauri CLI 2.13.1 : l'aide locale confirme la sous-commande `signer sign` et les options de signature; aucun fichier n'a été signé.
- Aucune compilation de bundle DEB/RPM/AppImage/NSIS/portable n'a été exécutée dans cette passe; aucune installation, désinstallation, mise à jour, première exécution WebView2 ou test multimédia réel n'a été faite. Aucun package n'est donc déclaré fonctionnel.

## Limites / verdict

- Windows NSIS x64 nécessite un runner Windows natif avec `makensis`; la construction, l'installation par utilisateur, le menu Démarrer, WebView2, désinstallation propre et conservation des paramètres doivent encore être exercés sur Windows réel. Le comportement de mise à jour conserve les données utilisateur seulement si l'application les stocke hors du répertoire d'installation; cela n'est pas testé ici.
- Le job prévu compile l'EXE portable par cross-compilation; aucun EXE produit par cette matrice n'a été lancé sur Windows. Aucun NSIS ARM64 n'est garanti. La signature Authenticode est absente.
- Linux amd64/arm64 et les formats DEB/RPM/AppImage sont non validés en exécution. Le support QEMU n'est pas déclaré; ARM64 dépend d'un runner natif.
- macOS est suspendu conformément à la décision; Android/iOS ne font pas partie de cette distribution desktop.
- Les caches et comparaisons froid/chaud attendent des runs réels; les installateurs et packages attendent les runners/variables ci-dessus.

VERDICT: PROBLEMS (publication complète bloquée tant que les runners Debian/Ubuntu x64 et Windows x64 NSIS ne sont pas configurés et que les packages ne sont pas construits/testés réellement)
