# ROADMAP — Jalons Backspace Client RS

> **Note 2026-12-18** : ce document est l'ancien découpage pré-Tauri (ère Iced).
> La roadmap active de la V1.0.0 est `analysis/TAURI_MIGRATION.md` (phases M0-M5 :
> M0 audit/scaffold, M1 portage desktop, M2 parité fonctionnelle, M3 mobile,
> M4 tests/sécurité, M5 packaging/CI-CD). Coordinateur : OpenCode (Hermes retiré).

> **Note 2026-12-20** : roadmap synchronisée sur TOUTES les branches nommées du fork
> KriKrixs (`upstream-kirikrixs`, fetch `--prune` du 2026-12-20). Inventaire des 32
> branches + décisions + paquets de travail F1-F12/R1 : `analysis/KRIKRIXS-BRANCHES-ROADMAP.md`.
> Référence client : `main`=`07afa6c8` (v1.13.0, intégré par `5d84922a`) ; référence de
> travail : `dev`=`671f50e5` (29 commits non-merge au-dessus de main). Règle permanente :
> aucune branche nommée ignorée ; toute exclusion est justifiée. Paquets P1 (AFK, épinglés,
> statut profil, pause caméra/partage, silence canal-affiché, photos verticales,
> confirmation join vocal, « You: » DM, présence vocale survol, spectateurs partage,
> changement d'instance login, bulles DM statut) — responsables : Claude (`frontend/`),
> Codex (`src-tauri/` vérification IPC). Jalons M2 (parité fonctionnelle) concerné.
> **Progression 2026-12-20** : F4 pause (`4df590b1`) + F1 AFK portés (`cefb981a`,
> preuves tsc 0/vitest 3609+1todo/build 0) ; F2 épinglés porté (`43e77c09`, preuves
> tsc 0/vitest 3627+1todo/build 0) ; F3 statut profil porté (`e3951a6c`, preuves
> tsc 0/vitest 3638+1todo/build 0) ; F5 silence canal-affiché porté (`b7ca62b4`,
> preuves tsc 0/vitest 3648+1todo/build 0) ; F7 confirmation join vocal porté
> (`b0f29f53`, preuves tsc 0/vitest 3684+1todo/build 0) ; F8 « You: » DM porté
> (`b1dcc823`, preuves tsc 0/vitest 3692+1todo/build 0, dmFormatters complété) ;
> R1 rendu (aucune commande Tauri requise), R2 enrichissement SessionSnapshot fait
> (`023402fb`, supportsPins/voiceUserStates/isAfk top-level du snapshot initial) ;
> F12 statut bulles DM porté (`ea763a92`, preuves tsc 0/vitest 3696+1todo/build 0,
> pastille STATUS_DOT_CLASS 1à1, test nouveau 81 lignes) ; F11 changement d'instance
> login porté (`c9a56f61`, preuves tsc 0/vitest 3701+1todo/build 0, drapeau
> CHANGE_INSTANCE_FLAG + InstancePicker prérempli/Annuler, test nouveau 71 lignes).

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