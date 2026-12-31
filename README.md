# PeerVox Client

[![CI](https://github.com/PeerVox/client/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/PeerVox/client/actions/workflows/ci.yml)
[![Release](https://github.com/PeerVox/client/actions/workflows/release.yml/badge.svg)](https://github.com/PeerVox/client/actions/workflows/release.yml)
[![Dependabot](https://img.shields.io/badge/Dependabot-activ%C3%A9-025E8C?logo=dependabot&logoColor=white)](https://github.com/PeerVox/client/security/dependabot)
[![Portage Rust](https://img.shields.io/badge/Portage%20Rust-95%25-DEA584?logo=rust&logoColor=white)](#portage-en-rust--95-)

Réimplémentation native en **Rust** du client [Backspace](https://github.com/TheZwiss/backspace), de Jannis Braun — plateforme de communication auto-hébergée (texte, voix, vidéo, fédération).

- **Dépôt :** https://github.com/PeerVox/client
- **Dépôt principal (amont) :** https://github.com/PeerVox/PeerVox
- **Projet d'origine :** https://github.com/TheZwiss/backspace
- **Commit upstream de référence :** `c3290e3c8c1077dbaefc71d215113406096eaafe` (v1.12.0, 2026-11-25)
- **Version modifiée :** PeerVox est dérivé de Backspace ; il n'est pas la version officielle.
- **Licence :** AGPL-3.0-only (compatible upstream — mentions upstream respectées)
- **Plateformes cibles :** Windows, Linux, macOS ; Android et iPhone en test

## Portage en Rust : 95 %

Estimation au 25/12/2026.

| Partie | État |
|---|---|
| Couche native : fenêtre, trousseau, mises à jour, correctif GStreamer | ✅ en Rust |
| Appels vocaux et vidéo sous Linux ([`voice-engine`](voice-engine/README.md)) | ✅ en Rust |
| Build, CI et publication (`cargo xtask`) | ✅ en Rust |
| Son par application au partage d'écran, sous Linux | ⏳ à écrire |
| `install.sh` et quelques petits scripts | conservés tels quels |

L'interface n'entre pas dans ce calcul : elle reste en React, reprise de PeerVox/PeerVox ([ADR-0007](https://github.com/PeerVox/client/wiki/ADR-0007-tauri2-et-reutilisation-frontend)).

## Installation

Les versions sont publiées sur la page [Releases](https://github.com/PeerVox/client/releases).

| OS | Fichier | Mise à jour intégrée |
|---|---|---|
| Linux x86_64 | `install.sh` ci-dessous (AppImage, deb ou rpm) | ✅ AppImage |
| Windows x64 | `PeerVox-<version>-win-x64-setup.exe` (installeur) ou `-win-x64.exe` (portable) | ✅ installeur |
| macOS (Apple Silicon) | `PeerVox-<version>-macos-aarch64.dmg` (test, signature ad hoc) | — |
| Android (arm64) | `PeerVox-<version>-android-aarch64.apk` (test) | ✅ dans l'application |
| iPhone (arm64) | `PeerVox-<version>-ios-aarch64-unsigned.ipa` (test, non signée) | — |

### Linux

```sh
curl -fsSL https://raw.githubusercontent.com/PeerVox/client/main/install.sh | bash
```

Le script propose la version et le format (AppImage, deb ou rpm), vérifie l'empreinte SHA-256 publiée par GitHub (et refuse un fichier sans empreinte) et installe l'AppImage dans `/opt/peervox` (avec `sudo`). Sous Arch, il choisit l'AppImage Arch.

Options, à placer après `bash -s --` :

| Option | Effet |
|---|---|
| `--version v1.0.0-rc.43` | installe une version précise |
| `--format appimage\|deb\|rpm` | choisit le format |
| `--user` | installe dans `~/.local`, sans `sudo` |
| `--list` | liste les versions |
| `--uninstall` | retire l'installation AppImage |
| `--yes` | ne pose aucune question |

Le dossier `/opt/peervox` appartient à l'utilisateur qui installe, pour que la mise à jour intégrée puisse remplacer l'AppImage.

### Windows

Téléchargez l'installeur `PeerVox-<version>-win-x64-setup.exe` depuis les [Releases](https://github.com/PeerVox/client/releases) et lancez-le ; l'application se met ensuite à jour seule. L'EXE portable `-win-x64.exe` se lance sans installation mais ne se met pas à jour.

Les exécutables ne sont pas encore signés (Authenticode) : Windows SmartScreen affiche un avertissement au premier lancement (« Informations complémentaires » → « Exécuter quand même »).

### macOS

Le `.dmg` arm64 est une application de test : signature ad hoc, sans Developer ID ni notarisation. Au premier lancement, clic droit sur l'application puis « Ouvrir » (ou `xattr -dr com.apple.quarantine /Applications/PeerVox.app`). GStreamer est embarqué. Pas encore de mise à jour intégrée. Compilation : [`docs/BUILD_MACOS.md`](docs/BUILD_MACOS.md).

### Android

Téléchargez l'APK sur le téléphone, autorisez l'installation depuis des sources inconnues, puis ouvrez le fichier. L'application est en test : les appels passent par la WebView, sans notification quand elle est en arrière-plan.

Mise à jour : quand une version plus récente est publiée, l'application propose « Update » ou « Later ». « Later » n'est pas retenu : la proposition revient au lancement suivant, puis toutes les 4 heures. L'APK est téléchargé, sa signature minisign est vérifiée (même clé que les mises à jour desktop), puis Android demande de confirmer l'installation. La première fois, Android demande aussi d'autoriser PeerVox à installer des applications.

Les mises à jour exigent que chaque APK soit signé avec la même clé Android : voir [Clé de signature Android](#clé-de-signature-android). Un APK signé avec une autre clé (build de test) doit être désinstallé avant d'installer le suivant.

### iPhone

La `.ipa` n'est pas signée : elle ne s'installe pas telle quelle. Il faut la resigner avec un identifiant Apple (Sideloadly, AltStore) en attendant un compte Apple Developer. Pas de mise à jour dans l'application : iOS ne l'autorise pas hors App Store et TestFlight.

## Compilation depuis les sources

- macOS : [`docs/BUILD_MACOS.md`](docs/BUILD_MACOS.md)
- Windows : [Compilation Windows](https://github.com/PeerVox/client/wiki/Compilation-Windows)

### Clé de signature Android

La CI (`.github/workflows/mobile.yml`) signe l'APK avec la clé fournie par ces secrets du dépôt. Sans eux, elle génère une clé jetable à chaque build, et Android refuse alors toute mise à jour par-dessus l'installation existante.

| Secret | Contenu |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | fichier keystore (`.jks`) encodé en base64 |
| `ANDROID_KEYSTORE_PASSWORD` | mot de passe du keystore |
| `ANDROID_KEY_ALIAS` | alias de la clé |
| `ANDROID_KEY_PASSWORD` | mot de passe de la clé |

Création, sur un poste de confiance (jamais dans un dépôt ni dans un outil tiers) :

```sh
keytool -genkeypair -v -keystore peervox-release.jks -alias peervox -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 peervox-release.jks   # valeur de ANDROID_KEYSTORE_BASE64
```

Gardez une copie du keystore et de ses mots de passe hors du dépôt : sans eux, aucune mise à jour n'est plus possible pour les téléphones déjà installés.

Au tag, l'APK est aussi signé avec minisign (`TAURI_SIGNING_*`, comme les paquets desktop) et ajouté au manifeste de mise à jour sous `android-aarch64`. Son `versionCode` augmente d'une version à l'autre : `1.0.0-rc.54` donne 10000054, `1.0.0` donnera 10000999.

## Principes

- Client natif Rust performant, sécurisé, maintenable, visuellement moderne.
- Compatibilité fonctionnelle maximale avec le serveur Backspace officiel.
- Le serveur **n'est pas réécrit** à ce stade.
- Aucune invention de comportement protocole : tout est vérifié contre la source upstream.

## État

Toute la documentation est dans le [wiki](https://github.com/PeerVox/client/wiki) : [installation](https://github.com/PeerVox/client/wiki/Installation), [guide utilisateur](https://github.com/PeerVox/client/wiki/Guide-utilisateur), [feuille de route](https://github.com/PeerVox/client/wiki/Feuille-de-route), [état des critères de release](https://github.com/PeerVox/client/wiki/%C3%89tat-des-crit%C3%A8res-de-release), [journal du projet](https://github.com/PeerVox/client/wiki/Journal-du-projet).

## Arborescence documentaire

| Fichier | Rôle |
|---|---|
| `AGENTS.md` | Organisation des agents et responsabilités |
| `SECURITY.md` | Exigences et audits de sécurité |
| `CHANGELOG.md` | Journal des versions |
| `docs/BUILD_MACOS.md` | Compilation macOS |
| [Wiki](https://github.com/PeerVox/client/wiki) | Architecture, protocole, tests, packaging, décisions d'architecture (ADR), parité, feuille de route |
| `analysis/` | Livrables de rétro-ingénierie Phase 1 |