# M5 — CI/CD Gitea pour les pré-releases Windows

## Périmètre du workflow

Le workflow `.gitea/workflows/windows-rc.yml` ne démarre que sur un push de tag `v1.0.0-rc.*` ou par `workflow_dispatch` avec un tag explicite de ce format. Il utilise le runner confirmé `ubuntu-latest`. Le dispatch vérifie le tag et checkout ce tag en détaché; le SHA de `HEAD` après checkout est celui compilé et inscrit dans la release.

## Gates et build

Avant la compilation de release et la publication, le job exécute `cargo test --workspace --locked`, Clippy avec `-D warnings`, `cargo fmt --check` sur les deux workspaces Rust, Vitest frontend et `cargo audit` sur les deux lockfiles. Toute étape échouée interrompt le job, donc empêche build/package/publication.

Le frontend est installé depuis `frontend/pnpm-lock.yaml` et compilé avec pnpm 10.34.3. La cible Rust est `x86_64-pc-windows-msvc`; `cargo-xwin` télécharge/prépare le SDK MSVC. Clang/LLVM, CMake, NASM et Perl sont installés pour la chaîne native aws-lc-sys. Le build Tauri release est lancé après la création de `frontend/dist`.

Le livrable principal est un ZIP portable contenant l'exécutable compilé et un README WebView2. `SHA256SUMS` contient le checksum SHA-256 du ZIP. Le runner Linux n'est pas considéré comme environnement compatible MSI/NSIS; cette étape est explicitement ignorée sans bloquer le ZIP.

## Publication et garde-fous

Après succès de tous les contrôles, du build et du packaging, le workflow utilise `GITEA_TOKEN` s'il est configuré, sinon le token `github.token` du run. Le jeton est passé à curl via l'environnement et n'est jamais affiché. La permission déclarée est `contents: write` pour permettre la création/upload de release; le compte doit être limité au dépôt.

Avant création, l'API Gitea est interrogée pour le tag. Un release existant provoque un échec; aucun asset ni release existant n'est écrasé. Seul un HTTP 404 autorise la création. Le release est `prerelease: true`, contient les commits depuis le RC précédent, le SHA compilé et les limitations, puis reçoit le ZIP et le fichier de checksum.

## Limites documentées

- WebView2 Runtime est requis et n'est pas inclus dans le ZIP.
- Le binaire n'est pas signé.
- La compilation croisée ne valide pas l'exécution ni les notifications sur un poste Windows.
- Aucun MSI/NSIS n'est produit par le runner Ubuntu dans ce workflow.
- Aucun workflow n'est déclenché sur branches, pull requests ou tags hors de `v1.0.0-rc.*`.
- La validation locale prouve la syntaxe YAML; seul un run sur l'instance Gitea confirmera l'interopérabilité exacte de ses versions d'Actions, permissions et API release.

## État

Workflow créé; YAML et scripts embarqués validés localement. Le run Gitea n'a pas été déclenché depuis cette tâche et la publication réelle reste à vérifier sur l'instance.

VERDICT: COMPLETE (workflow limité aux RC, gates bloquants, packaging portable et publication Gitea sans écrasement configurés)
