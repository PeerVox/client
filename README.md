# PeerVox Client

Réimplémentation native en **Rust** du client [Backspace](https://github.com/TheZwiss/backspace), de Jannis Braun — plateforme de communication auto-hébergée (texte, voix, vidéo, fédération).

- **Dépôt :** https://github.com/PeerVox/client
- **Source upstream (référence) :** https://github.com/TheZwiss/backspace
- **Commit upstream de référence :** `c3290e3c8c1077dbaefc71d215113406096eaafe` (v1.12.0, 2026-11-25)
- **Version modifiée :** PeerVox est dérivé de Backspace ; il n'est pas la version officielle.
- **Licence :** AGPL-3.0-only (compatible upstream — mentions upstream respectées)
- **Plateformes cibles :** Windows, Linux, macOS

## Principes

- Client natif Rust performant, sécurisé, maintenable, visuellement moderne.
- Compatibilité fonctionnelle maximale avec le serveur Backspace officiel.
- Le serveur **n'est pas réécrit** à ce stade.
- Aucune invention de comportement protocole : tout est vérifié contre la source upstream.

## État

Voir `PROGRESS.md`, `ROADMAP.md`, `BACKLOG.md` et `docs/RELEASE_CHECKLIST.md` (état réel des critères V1.0.0). Installation : `docs/INSTALL.md` ; utilisation : `docs/USER_GUIDE.md`.

## Arborescence documentaire

| Fichier | Rôle |
|---|---|
| `AGENTS.md` | Organisation des agents et responsabilités |
| `ARCHITECTURE.md` | Architecture Rust cible |
| `ROADMAP.md` | Jalons M0 → M10 |
| `BACKLOG.md` | Tâches, dépendances, critères d'acceptation |
| `PROTOCOL.md` | Contrats réseau (REST, WebSocket, auth, fédération) |
| `FEATURE_PARITY.md` | Matrice de parité fonctionnelle avec l'original |
| `PROGRESS.md` | Avancement réel et preuves |
| `TESTING.md` | Stratégie de tests et gates qualité |
| `SECURITY.md` | Exigences et audits de sécurité |
| `CHANGELOG.md` | Journal des versions |
| `docs/adr/` | Décisions d'architecture |
| `analysis/` | Livrables de rétro-ingénierie Phase 1 |