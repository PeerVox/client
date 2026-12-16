# ARCHITECTURE — Client Backspace RS (Rust natif)

Source d'inspiration : `analysis/rust-stack.md` (VERDICT COMPLETE, versions vérifiées crates.io le 2026-12-16).
Objectif : client natif multiplateforme (Windows/Linux/macOS) compatible fonctionnellement avec le serveur Backspace officiel, sans réécrire le serveur ni encapsuler le client TypeScript.

## 1. Principes directeurs

- **KISS / YAGNI** : pas de sur-ingénierie ; commencer minimal, itérer.
- **Séparation protocole / logique / UI** : le protocole est independent de l'UI pour faciliter les tests et un futur TUI/CLI.
- **Origin-aware** : chaque ressource (space, channel, DM, ami) appartient à une instance d'origine ; le client route les requêtes vers la bonne instance.
- **Sécurité** : secrets (token JWT) dans le keyring OS ; jamais en clair ; TLS via rustls.
- **Licence** : projet AGPL-3.0 (compatibilité avec l'upstream).

## 2. Workspace Cargo proposé (7 crates)

D'après `rust-stack.md` :

| Crate | Rôle | Dépendances clés |
|---|---|---|
| `protocol` | Types sérialisés (DTO REST, événements WS, ErrorCode), snowflake, validation | serde, serde_json, thiserror |
| `core` | Logique métier : stores (état applicatif), gestion sessions multi-instances, origination | tokio, protocol |
| `transport` | Client HTTP (reqwest/rustls), client WS (tokio-tungstenite), reconnexion, handshake auth | reqwest, tokio-tungstenite, protocol |
| `media` | Voix/vidéo LiveKit, audio (capture/playback), éventuellement screen capture | livekit SDK 0.13, cpal, rodio |
| `secrets` | Stockage sécurisé token/préférences (keyring) | keyring |
| `ui` | Interface utilisateur (Iced) | iced 0.14, core, transport |
| `app` | Assembleur : config, CLI args, point d'entrée, wiring | ui, core, transport, media, secrets |

**Repli GUI** : egui/eframe 0.38 si Iced présente des gaps (accessibilité, performance sur certains scénarios).

## 3. Versions recommandées (vérifiées crates.io 2026-12-16)

- **GUI** : Iced 0.14.0 (MIT, wgpu, bon scroll) — repli egui/eframe 0.38.1.
- **Async runtime** : Tokio 1.54.2.
- **HTTP** : reqwest 0.13.5 (features rustls).
- **WebSocket** : tokio-tungstenite 0.30.0.
- **LiveKit** : SDK officiel `livekit` 0.13.0 (capture écran + APM intégrés, Win/macOS/Linux).
- **Audio** : cpal 0.18.2 (capture), rodio 0.23.0 (playback).
- **Screen capture** : xcap 0.9.10 (gap Wayland — à documenter).
- **Secrets** : keyring (architecture keyring-core v5, keyring-core 1.1.0).
- **Build/release** : cargo-dist 0.34.0.

**Risques documentés** (rust-stack.md) :
- Toutes les versions clés en `0.x` → pinner strictement.
- Build libwebrtc lourd (temps de compilation, taille binaire).
- Wayland non couvert par xcap (screen capture).
- Licence Slint à trancher si envisagée (non retenue).
- Accessibilité Iced en cours d'amélioration.
- Auto-update maison à planifier (hors Tauri, car client natif).

## 4. Modèle de données client (cœur)

Inspiré des stores Zustand du client web (~40 stores) et des analyses protocole :

- **AuthStore** : session JWT, utilisateur courant, statut choisi, statusAuthority.
- **SpaceStore** : spaces (avec channels, rôles, membres), layout, catégories.
- **ChannelStore** : messages (pagination/ancrage), read states, typing, réactions.
- **DmStore** : conversations 1-1/groupe, clés (oneOnOneKey vs UUID), tombstones.
- **SocialStore** : amis, demandes, découverte, mutuals.
- **VoiceStore** : room LiveKit courante, mute/deaf/cam, device selection.
- **PresenceStore** : statuts, activités (ephemeral), replica presence.
- **InstanceStore/FederationStore** : instances connues, origination, fan-out explore/directory, layout LWW.
- **SettingsStore** : settings instance/streaming, notification settings, sons.
- **SearchStore** : résultats recherche, around/jump.

## 5. Transport et reconnexion

- **HTTP** : reqwest avec base URL configurable ; Bearer JWT automatique ; gestion erreurs `code` stables.
- **WS** : tokio-tungstenite ; handshake `auth` < 10 s ; heartbeat (ping/pong) ; reconnexion exponentielle avec re-sync (clear cache + force-reload canal ouvert au 1er `ready`).
- **Origin routing** : chaque requête porte l'instance d'origine de la ressource ; fan-out pour explore/directory (multi-instance).

## 6. Uploads (tus)

- Porter le protocole tus (pas de SDK Rust officiel) : reqwest + création/patch des uploads, reprise après interruption.
- Ownership guard côté serveur ; rate 30/min.

## 7. Sécurité

- Token JWT dans le keyring OS (jamais en fichier clair).
- rustls pour TLS (pas d'openssl système).
- Pas de secrets commités ; `.env` pour config sensible.
- Respect des erreurs serveur (`account_deleted`, `passwordChangedAt` révocation).

## 8. Packaging / distribution

- cargo-dist 0.34.0 pour les releases multiplateforme.
- macOS : signature ad-hoc ou certificate (à trancher) ; dmg.
- Linux : AppImage / deb / flatpak (à définir).
- Windows : MSI / exe.
- Auto-update : maison (pas Tauri) — à planifier en V2.

## 9. Chemin critique V1 (M0 → M1)

1. **M0** : squelette workspace (7 crates), transport HTTP+WS minimal, auth (login/register/JWT), connection WS handshake.
2. **M1** : spaces/channels/messages de base (liste, envoi, pagination), auth flow complet, UI minimale Iced.
3. **M2+** : DM, voix LiveKit, social, recherche, fédération, admin, uploads tus, sons.

**AMBIGU** : le choix Iced vs egui doit être tranché par un spike (benchmark scroll + accessibilité) ; la gestion multi-instances origin-aware est la partie la plus complexe (fan-out, LWW layout, epoch guard).

VERDICT: COMPLETE — architecture Rust basée sur rust-stack.md (workspace 7 crates, versions vérifiées, risques documentés, chemin critique V1).