# ARCHITECTURE — Architecture Rust cible

> ⏳ **En attente de consolidation Phase 1.** Cette section sera complétée après l'analyse du client upstream et l'étude de la stack Rust (`analysis/rust-stack.md`). Les décisions structurantes seront formalisées dans `docs/adr/`.

## Direction actuelle (à valider)

- Langage : Rust stable.
- Structure : **Cargo Workspace** modulaire, séparant clairement :
  - interface (UI),
  - protocole réseau (REST/WebSocket/auth),
  - logique métier,
  - communications multimédias (voix/vidéo/partage d'écran),
  - intégrations système (troussier, notifications, deep links, auto-update).
- Framework graphique : choix argumenté (Iced / egui / Slint / Dioxus / Tauri) — **pas arbitraire**, selon perf CPU/RAM, qualité UI, multiplateforme, GPU, audio/vidéo, partage d'écran, maintenabilité, maturité.
- Runtime async : Tokio.
- Réseau : Reqwest + Serde + tokio-tungstenite.
- Médias : SDK LiveKit Rust ou alternative WebRTC vérifiée.
- Identifiants : troussier OS (jamais en clair).

## ADRs attendus

- Choix du framework graphique.
- Structure du workspace.
- Stratégie médias (LiveKit vs webrtc).
- Stockage sécurisé des identifiants.
- Stratégie de packaging/installateurs.