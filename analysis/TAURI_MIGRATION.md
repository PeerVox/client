# TAURI_MIGRATION — Plan de migration Electron → Tauri 2

## Stratégie

PORTER BACKSPACE, PAS REINVENTER BACKSPACE.

- Tauri 2 en remplacement d'Electron
- Réutilisation du frontend upstream conformément à sa licence
- Conservation des fonctionnalités et de l'expérience utilisateur
- Migration progressive des services natifs vers Rust
- Compatibilité avec les serveurs Backspace upstream sans modification de protocole

## Plateformes cibles

- Windows x64 et ARM64
- Linux x64 et ARM64
- macOS Intel et Apple Silicon
- Android
- iOS

## Architecture cible

```
backspace-clientrs/
├── src-tauri/           # Backend Rust (Tauri 2)
│   ├── src/
│   │   ├── main.rs      # Point d'entrée Tauri
│   │   ├── commands.rs  # Commandes IPC
│   │   ├── state.rs     # État global
│   │   └── lib.rs       # Réexport crates
│   ├── Cargo.toml       # Dépendances Tauri + crates existantes
│   ├── tauri.conf.json  # Configuration Tauri
│   └── capabilities/    # Permissions Tauri
├── frontend/            # Frontend upstream (React/TypeScript)
│   ├── src/             # Code source upstream
│   ├── package.json     # Dépendances frontend
│   └── vite.config.ts   # Configuration build
├── crates/              # Crates Rust existantes (réutilisation)
│   ├── protocol/        # Types DTO + événements WS
│   ├── transport/       # Client HTTP + WS
│   ├── core/            # Stores + logique métier
│   ├── secrets/         # Keyring natif
│   ├── media/           # LiveKit (audio/vidéo)
│   ├── ui/              # Iced (legacy, à migrer)
│   └── app/             # CLI (legacy)
└── .gitea/workflows/    # CI/CD Gitea Actions
```

## Crates Rust réutilisables

| Crate | État | Réutilisation Tauri |
|---|---|---|
| protocol | ✅ Fonctionnel | Types DTO, événements WS |
| transport | ✅ Fonctionnel | Client HTTP reqwest + WS tokio-tungstenite |
| core | ✅ Fonctionnel | Stores Space/Channel/Message/DM |
| secrets | ✅ Fonctionnel | Keyring natif (Windows/macOS/Linux) |
| media | ⚠️ Partiel | LiveKit SDK (audio/vidéo) |
| ui | ⚠️ Legacy | Iced (remplacé par frontend upstream) |
| app | ⚠️ Legacy | CLI (remplacé par src-tauri/) |

## Dépendances Electron identifiées

Fichiers upstream utilisant Electron :
- packages/web/src/components/voice/ScreenShareSetup.tsx
- packages/web/src/components/voice/StreamQualityControls.tsx
- packages/web/src/components/modals/settingsPanels/DesktopPanel.tsx
- packages/web/src/components/modals/settingsPanels/DesktopDownloadPanel.tsx
- packages/web/src/utils/describeEnvironment.test.ts
- packages/web/src/utils/systemAudioNote.ts
- packages/web/src/platform/desktopDownload.test.ts
- packages/web/src/platform/desktopDownload.ts

Équivalents Tauri :
- Electron IPC → Tauri commands (invoke)
- Electron API (app, dialog, etc.) → Tauri APIs correspondantes
- Electron main process → Tauri backend Rust
- Electron renderer process → Tauri frontend WebView

## Phases

### M0 — Audit et préparation (en cours)
- Audit état réel du dépôt et des agents
- Sauvegarde travail Iced existant
- Identification commit upstream de référence
- Vérification licence et conditions réutilisation
- Cartographie frontend upstream
- Identification dépendances Electron et équivalents Tauri
- Identification crates Rust réutilisables
- Vérification limitations WebView et plugins Tauri

### M1 — Portage desktop
- Intégration frontend existant
- Remplacement Electron par Tauri 2
- Implémentation fonctionnalités natives nécessaires
- Connexion aux instances Backspace
- Restauration sessions via stockage sécurisé natif
- Configuration permissions Tauri
- Vérification fonctionnalités existantes

### M2 — Parité fonctionnelle
- Authentification et persistance sessions
- Gestion instances et fédération
- Espaces, catégories et salons
- Messages privés et groupes
- Messages temps réel
- Réactions et pièces jointes
- Recherche et notifications
- Invitations et permissions
- Présence, profils et paramètres
- Administration
- Appels audio et vidéo
- Sélection périphériques
- Partage d'écran
- Raccourcis globaux
- Intégration système et mises à jour

### M3 — Mobile
- Initialisation cibles Android et iOS
- Adaptation navigation et interactions tactiles
- Gestion clavier virtuel et safe areas
- Intégration stockage sécurisé mobile
- Gestion notifications push
- Vérification permissions caméra et microphone
- Vérification appels en arrière-plan
- Vérification cycle de vie application
- Documentation limitations chaque plateforme

### M4 — Tests et validation
- Tests réels entre alice et bob
- Connexion, envoi/réception messages
- Messages privés, salons
- Pièces jointes, reconnexion
- Persistance sessions
- Audio et vidéo, partage d'écran
- Comparaison client Tauri vs client upstream

### M5 — CI/CD et distribution
- Windows : EXE portable, MSI ou installateur NSIS
- Linux : AppImage et DEB
- macOS : DMG
- Android : APK et AAB
- iOS : build et archive sur runner macOS

## Orchestration

| Agent | Responsabilités |
|---|---|
| Claude | Frontend upstream, intégration Tauri 2, migration composants Electron, navigation, responsive, audio/vidéo/LiveKit, tests graphiques |
| Codex | Architecture Rust/Tauri 2, réutilisation crates, migration fonctions natives, IPC/commandes, auth/keyring/secrets, permissions Tauri, builds/CI, tests intégration/sécurité |
| Hermes | Roadmap/backlog, distribution tâches Herdr, arbitrages, vérification livrables, revues croisées, commits/push/CI, coordination pré-releases |

## Licence

Upstream : AGPL-3.0-only
Conditions de réutilisation : respect de la licence AGPL-3.0, attribution maintenue.

VERDICT: COMPLETE — plan de migration Tauri 2 établi, phases M0-M5 définies, orchestration Claude/Codex/Hermes configurée.