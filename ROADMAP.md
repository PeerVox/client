# ROADMAP — Jalons Backspace Client RS

> **Note 2026-12-18** : ce document est l'ancien découpage pré-Tauri (ère Iced).
> La roadmap active de la V1.0.0 est `analysis/TAURI_MIGRATION.md` (phases M0-M5 :
> M0 audit/scaffold, M1 portage desktop, M2 parité fonctionnelle, M3 mobile,
> M4 tests/sécurité, M5 packaging/CI-CD). Coordinateur : OpenCode (Hermes retiré).

Découpage en jalons. Chaque tâche a un responsable, des dépendances, des critères d'acceptation et des tests associés (voir `BACKLOG.md`).

| Jalon | Intitulé | Dépendances | Statut |
|---|---|---|---|
| **M0** | Analyse et architecture | — | 🟡 En cours |
| **M1** | Fondations Rust et authentification | M0 | ⬜ |
| **M2** | Espaces, salons, utilisateurs et permissions | M1 | ⬜ |
| **M3** | Messagerie en temps réel | M2 | ⬜ |
| **M4** | Messages privés, amis et notifications | M3 | ⬜ |
| **M5** | Transfert de fichiers et recherche | M3 | ⬜ |
| **M6** | Communications vocales | M3 | ⬜ |
| **M7** | Vidéo et partage d'écran | M6 | ⬜ |
| **M8** | Fédération et fonctionnalités avancées | M3 | ⬜ |
| **M9** | Optimisation, sécurité et packaging | M1–M8 | ⬜ |
| **M10** | Release V1 stable | M9 | ⬜ |

## Phase 1 — Rétro-ingénierie fonctionnelle (M0)

Aucun développement applicatif avant validation de cette phase.

- [x] Clone upstream + commit de référence enregistré (`c3290e3c…`)
- [x] Cartographie Graphify du code client (`analysis/graphify/`)
- [ ] Analyse protocole API/WebSocket (`analysis/protocol-api.md`)
- [ ] Analyse client web (`analysis/web-client.md`)
- [ ] Analyse desktop/Electron (`analysis/desktop-native.md`)
- [ ] Matrice de parité fonctionnelle (`analysis/feature-parity.md`)
- [ ] Étude stack Rust (`analysis/rust-stack.md`)
- [ ] Consolidation → `PROTOCOL.md`, `FEATURE_PARITY.md`, `ARCHITECTURE.md`
- [ ] Validation M0

## Phase 2 — Architecture Rust (M0)

- Étude comparative GUI (Iced, egui, Slint, Dioxus, Tauri)
- Choix argumenté du framework graphique (ADR)
- Architecture Cargo Workspace modulaire (ADR)
- Stockage sécurisé des identifiants (ADR)

## Phase 3 — Plan de développement

- Matrice de parité fonctionnelle consolidée
- Backlog découpé avec responsables et critères d'acceptation

## Definition of Done — V1

Fonctionnelle, native Rust, compatible serveur officiel, stable/sécurisée, multiplateforme, documentée, testée automatiquement, distribuable (binaires/installateurs), gains de performances **mesurés**.

**Critère bloquant ajouté (2026-12-18)** : gestion complète des fenêtres desktop
(F1-F9 : fermer, réduire, maximiser/restaurer, déplacer, redimensionner,
double-clic titre, plein écran, mémorisation taille/position, multi-écrans),
conventions natives par OS, mobile sans contrôles desktop, validation réelle par
plateforme. Spécification : `analysis/V1-WINDOW-CONTROLS.md`. Aucune RC distribution
sans ce correctif intégré et validé (cible : RC12). Pas d'Electron.