# Compilation macOS

Aucun paquet macOS n'est publié : il faut compiler l'application sur un Mac (Apple Silicon ou Intel).

> **État :** le code Rust est vérifié pour `aarch64-apple-darwin` et `x86_64-apple-darwin` avec
> `cargo check`, depuis Linux. La compilation complète et l'exécution sur un vrai Mac restent à confirmer.

## Prérequis

- Outils en ligne de commande Xcode (compilateur C et SDK macOS) : `xcode-select --install` ;
- Rust stable, avec [rustup](https://rustup.rs) ;
- [Node.js](https://nodejs.org) 22, la version utilisée par la CI (`npx` télécharge pnpm et l'outil Tauri) ;
- un accès au dépôt GitHub, tant qu'il est privé.

Si la compilation de `aws-lc-sys` réclame CMake, l'installer avec `brew install cmake`.

GStreamer et WebKitGTK ne servent que sous Linux : macOS utilise la WebView du système.

## Construire l'application

```sh
git clone https://github.com/PeerVox/client.git
cd client

# Interface
npx --yes pnpm@10.34.3 --dir frontend install --frozen-lockfile
npx --yes pnpm@10.34.3 --dir frontend build

# Application
cd src-tauri
npx --yes @tauri-apps/cli@2.13.1 build --bundles app --config '{"build":{"beforeBuildCommand":null}}'
```

`beforeBuildCommand` est désactivé parce que l'interface est déjà construite, et que cette commande
cherche `frontend` au mauvais endroit quand Tauri est lancé depuis `src-tauri`.

L'application est `src-tauri/target/release/bundle/macos/PeerVox.app`. Depuis `src-tauri` :

```sh
open target/release/bundle/macos/PeerVox.app
```

Pour l'installer, la glisser dans `Applications`. Pour obtenir aussi une image disque, remplacer
`--bundles app` par `--bundles app,dmg` ; le fichier est créé dans `target/release/bundle/dmg`.

Le paquet vise l'architecture du Mac qui compile.

## Mettre à jour

La mise à jour intégrée ne fonctionne pas pour une application compilée ainsi. Lancer `git pull`, puis
reprendre les commandes à partir de l'étape « Interface ».

## Micro et caméra

macOS demande l'autorisation au premier appel. En cas de refus, la rétablir dans *Réglages Système >
Confidentialité et sécurité > Microphone* (ou *Caméra*), puis relancer l'application. macOS peut
redemander ces autorisations après une nouvelle compilation.

## Limite connue

L'application n'est ni signée avec un certificat Apple ni notarisée. Elle est prévue pour le Mac qui
l'a compilée ; copiée sur un autre, elle sera bloquée par Gatekeeper.
