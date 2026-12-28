# Compilation macOS

Aucun paquet macOS n'est publié : il faut compiler l'application sur un Mac (Apple Silicon ou Intel).

> **État :** l'application a déjà été compilée et lancée sur un Mac. Le moteur vocal natif, lui, n'est
> vérifié que par `cargo check` depuis Linux : sa compilation complète et les appels restent à confirmer.

## Prérequis

- Outils en ligne de commande Xcode (compilateur C et SDK macOS) : `xcode-select --install` ;
- Rust stable, avec [rustup](https://rustup.rs) ;
- [Node.js](https://nodejs.org) 22, la version utilisée par la CI (`npx` télécharge pnpm et l'outil Tauri) ;
- GStreamer, avec [Homebrew](https://brew.sh) : `brew install gstreamer pkgconf` ;
- un accès au dépôt GitHub, tant qu'il est privé.

Si la compilation de `aws-lc-sys` réclame CMake, l'installer avec `brew install cmake`.

## Construire l'application

```sh
git clone https://github.com/PeerVox/client.git
cd client
cargo xtask build-macos
open src-tauri/target/release/bundle/macos/PeerVox.app
```

La commande construit le moteur vocal (`voice-engine/`), l'interface, puis l'application. La première
fois, elle télécharge aussi le SDK LiveKit et libwebrtc.

Pour l'installer, la glisser dans `Applications`. GStreamer doit rester installé sur ce Mac.

Le paquet vise l'architecture du Mac qui compile.

## Mettre à jour

La mise à jour intégrée ne fonctionne pas pour une application compilée ainsi. Lancer `git pull`, puis
`cargo xtask build-macos`.

## Micro et caméra

macOS demande l'autorisation au premier appel. En cas de refus, la rétablir dans *Réglages Système >
Confidentialité et sécurité > Microphone* (ou *Caméra*), puis relancer l'application. macOS peut
redemander ces autorisations après une nouvelle compilation.

Si personne ne vous entend juste après avoir accepté, relancer l'application.

## Son des appels

Les appels passent par un moteur natif, avec anti-écho et suppression de bruit RNNoise, et non par la
WebView. S'il ne démarre pas, un message l'indique au début de l'appel, qui passe
alors par la WebView, sans anti-écho. Pour vérifier :

```sh
grep moteur ~/Library/Logs/chat.backspace.client/diagnostics.log | tail
```

« moteur natif prêt » doit apparaître.

**Casque Bluetooth :** dès que son propre micro sert, macOS le passe en mode appel, en qualité réduite,
quelle que soit l'application. Avec le micro « par défaut », PeerVox prend donc celui du Mac, ou un micro
USB. Choisir le micro du casque dans les réglages vocaux ramène le mode appel.

## Trousseau

Les jetons de connexion sont rangés dans le trousseau par l'outil `security` de macOS. L'application
n'ayant pas de signature Apple stable, un accès direct demanderait le mot de passe à chaque lancement.
En contrepartie, un autre programme de la même session peut les lire par ce même outil.

En venant d'une version plus ancienne, il faut se reconnecter une fois. Les anciens éléments
« backspace-client » ne servent plus et peuvent être supprimés dans *Trousseaux d'accès*.

## Limites connues

- Le partage d'écran envoie l'écran principal, sans choix de fenêtre et sans le son du système.
- L'application n'est ni signée avec un certificat Apple ni notarisée. Elle est prévue pour le Mac qui
  l'a compilée ; copiée sur un autre, elle sera bloquée par Gatekeeper.
