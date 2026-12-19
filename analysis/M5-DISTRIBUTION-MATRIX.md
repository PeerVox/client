# M5 — Matrice de distribution multiplateforme (spécification)

Date : 2026-12-19 — instruction utilisateur. Source de vérité pour la prochaine RC et au-delà.

**Mise à jour 2026-12-19 (priorités V1 bloquantes)** : **macOS suspendu** — traité ultérieurement via runners GitHub Actions. Priorités : vocal (Claude, correctif bloqué par déconnexion vocale sur instance de test) et installateurs NSIS Windows + packages Linux (Codex). La V1 n'est pas déclarée fonctionnelle sans validation réelle du vocal.

## Matrice cible

| OS | Artefacts | Runner requis | Notes |
|---|---|---|---|
| Windows x64 | EXE portable + installateur NSIS | Windows x64 (ou cross xwin + makensis, à valider) | Aucun ZIP portable (règle 2026-12-18) |
| Windows ARM64 | EXE portable | Windows ARM64 ou cross | NSIS ARM64 : support Tauri/NSIS limité — vérifier honnêtement, ne pas promettre |
| Linux amd64 | DEB, RPM, AppImage | Linux x64 | Icônes, menus, `.desktop`, dépendances déclarées |
| Linux arm64 | DEB, RPM, AppImage | Linux arm64 ou QEMU | À confirmer selon runners disponibles |
| macOS Intel | DMG x64 | macOS runner | Signature/notarisation si certificats disponibles |
| macOS Apple Silicon | DMG ARM64 | macOS runner | Idem |

## Règles de publication

1. **Une seule pré-release Gitea** par RC regroupant tous les paquets.
2. Publication directe des EXE, DEB, RPM, AppImage, DMG — jamais d'archives ZIP/TAR d'exécutables (règle permanente).
3. `SHA256SUMS` calculé sur les fichiers distribués, toutes plateformes.
4. Vérification systématique : architecture de chaque artefact (`file`, checksums), nommage cohérent `Backspace-v1.0.0-rc.N-<os>-<arch>.<ext>`.
5. Métadonnées de mise à jour automatique Tauri (updater : `latest.json` + signatures minisign) préparées ; clés absentes = étape désactivée non bloquante, jamais inventée.
6. **macOS non bloquant** : si certificats/runner absents, Windows et Linux publient quand même.
7. **Aucun package déclaré fonctionnel sans test** : marquer explicitement « construit, non testé » dans les notes de release tant que non validé sur plateforme réelle.

## Infrastructure CI/CD

- Paralléliser les jobs par OS/arch sur les runners disponibles.
- Réutiliser le cache distribué Ceph S3 (sccache v0.21.0, prefix par namespace ; bucket Actions `gitea-ci-cache`).
- Auditer les dépendances cachables : Cargo (registry+git), pnpm, npm, SDK xwin, outils de compilation (sccache, llvm, makensis, linuxdeploy…), images Docker de build précompilées.
- Clés de cache par OS + architecture + toolchain + lockfile.
- Mesurer et rapporter : cache hits, durées de compilation par job.

## Répartition

- **Claude** : compatibilité fonctionnelle et graphique multiplateforme (rendu Linux/macOS, décorations natives, icônes/menus, intégration bureau).
- **Codex** : pipelines, compilation, packaging, distribution (workflow matrice, bundling Tauri par cible, SHA256SUMS, updater, publication Gitea).
- **OpenCode** : intégration, coordination, validation, suivi CI/CD, inventaire des runners nécessaires.

## Runners nécessaires (inventaire OpenCode)

- Existants : 3 runners Linux x64 (dont au moins un Alpine), cache S3 partagé `gitea-ci-cache` + Ceph `rust-ci-sccache`.
- **Windows x64** : obligatoire pour NSIS natif et validation EXE réelle (cross-bundle NSIS depuis Linux déjà échoué : « cannot find binary path », essai M1-WINDOWS-PACKAGING).
- **macOS (Apple Silicon recommandé)** : obligatoire pour DMG ; Intel DMG possible via runner x64 ou build croisé non supporté — vérifier.
- **Linux arm64** (ou QEMU) : pour DEB/RPM/AppImage arm64.
- **Windows ARM64** : optionnel (EXE via cross xwin aarch64-pc-windows-msvc possible depuis Linux ; runner natif préféré pour validation).
- Certificats Apple Developer + clés minisign updater : décision utilisateur (secrets Gitea).

VERDICT: COMPLETE — spécification établie ; implémentation déléguée (Codex pipelines/packaging, Claude compatibilité graphique).