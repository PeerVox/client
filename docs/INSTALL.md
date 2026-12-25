# Guide d'installation

## Depuis les sources (seule voie vérifiée)

Prérequis : Rust stable (`rust-toolchain.toml`), un compilateur C et `cmake` (le codec Opus est
compilé avec le projet). Sous Linux, les bibliothèques graphiques usuelles (Wayland ou X11,
Vulkan) pour la fenêtre Iced.

    git clone ssh://gitea@git.thelasky.fr/thelasky/backspace-clientrs.git
    cd backspace-clientrs
    cargo build --release -p peervox-app
    ./target/release/peervox --version

Le binaire est `target/release/peervox`. Le SDK LiveKit (voix/vidéo réelles) est derrière la
fonctionnalité optionnelle `sdk` de `crates/media` : elle exige `clang` 21 ou plus et sa
compilation est vérifiée, pas son exécution ; sans elle, aucune connexion audio/vidéo réelle n'est établie.

## Archives précompilées

La configuration cargo-dist 0.34.0 produit des archives pour Linux x86_64, macOS (Intel et
Apple Silicon) et Windows x86_64 avec une somme SHA-256 (`docs/PACKAGING.md`). Aucune release
n'est publiée à ce jour et aucun binaire n'est signé. Vérifier une archive :

    sha256sum -c peervox-app-x86_64-unknown-linux-gnu.tar.xz.sha256
    tar -xJf peervox-app-x86_64-unknown-linux-gnu.tar.xz

Sous macOS et Windows, un binaire non signé déclenche les avertissements du système (Gatekeeper,
SmartScreen).

## Mises à jour

Pas de mise à jour automatique : réinstaller une version plus récente à la main.

## Licence

AGPL-3.0-only, voir `LICENSE`. Le code est une réimplémentation cliente du projet Backspace
(AGPL-3.0, <https://github.com/TheZwiss/backspace>) ; les textes d'erreur anglais viennent de son
catalogue de traduction.
