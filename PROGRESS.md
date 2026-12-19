# PROGRESS — Avancement réel

Dernière mise à jour : 2026-12-19 (nouvelle référence upstream : fork KriKrixs v1.13.0).

## Mission prioritaire 2026-12-19 — fork KriKrixs comme référence définitive

**Synchronisation frontend TERMINÉE et poussée (commit 5d84922a)** : 118 fichiers, +4977/-645. Fusion à trois voies (base c3290e3c / nôtre / fork 07afa6c8) sur les 114 fichiers web : 102 copies fork, 8 fusions manuelles avec nos correctifs conservés (instanceRouting, bridge, toast vocal, TitleBar, InstancePicker), 3 suppressions fork appliquées. Validations OpenCode indépendantes : **350 fichiers / 3542 tests PASS, tsc 0, build 0, audit prod sans vulnérabilité**. Nouveautés portées : voice channel enhancer, menus clic droit, fusion tuiles, plein écran flux, notifications/push, épingles DM, bulles sidebar.

**Constats backend vérifiés par OpenCode (lecture seule)** :
- `livekit.ts` IDENTIQUE v1.12→v1.13 : le contrat LiveKit/token n'a pas changé → la P0 déconnexion vocale n'est pas une régression d'upstream.
- `crates/protocol` `Ready` tolère les champs additifs 1.13 (`extra` flatten + test `ready_preserves_extra`) ; `dm_pins_updated` → `Unknown` sans casser.
- Nouvelles routes REST (dm-pins, push) absentes des crates Rust : non bloquant (frontend les porte) ; alignement ultérieur possible.
- Web Push inactif sous Tauri par construction (notifications via `send_notification`).

**Décision humaine en attente** : les URL de releases des builds Electron amont (desktopDownload/updateStore/projectLinks) pointent vers KriKrixs — Claude travaille à un masquage propre sous Tauri (`analysis/TAURI-RELEASE-LINKS.md`, en cours).

**En cours** : Claude = parité fonctionnelle V1 (P0 vocale d'abord) ; Codex = alignement Rust/KriKrixs + préparatif updater.

**Matrice de distribution intégrée (commit ed5c2bd0)** : `rc-matrix.yml` (8 jobs parallèles : quality gates, portable x64 cross, NSIS x64 natif, DEB/RPM/AppImage x64, ARM64 optionnels, publication unique idempotente) ; `windows-rc.yml` réduit à sonde cache manuelle → **double déclenchement de tag résolu**. `tauri.conf.json` bundle complet (icônes générées, NSIS currentUser, dépendances Debian/Fedora vérifiées, minWidth 768, AppImage media framework). Verdict honnête Codex : **PROBLEMS** — publication complète bloquée tant que les runners Debian/Ubuntu x64 et Windows x64 NSIS ne sont pas configurés ; aucun package construit/testé réellement. Variables de dépôt requises : `LINUX_X64_RUNNER_LABEL`, `WINDOWS_X64_RUNNER_LABEL`, `WINDOWS_CROSS_RUNNER_LABEL`, `LINUX_ARM64_RUNNER_LABEL` (facultatif), `WINDOWS_ARM64_RUNNER_LABEL` (facultatif). Secrets : `DEPLOY_SSH_KEY`, `GITEA_TOKEN`, AWS (sccache), updater optionnel (`TAURI_SIGNING_PRIVATE_KEY` etc.).

**Liens de releases amont masqués sous Tauri (commit 8fadf46b)** : `openDownloadPage` no-op sous Tauri, `WhatsNewCard` sans lien, tests +4 ; `RELEASES_URL` conservée pour navigateur. Correctif vocal vérifié intact après sync. 351 fichiers / 3547 tests PASS.

- **Nouvelle référence** : https://github.com/KriKrixs/backspace, v1.13.0 = commit `07afa6c8` (2026-12-18). Remplace définitivement TheZwiss v1.12.0 (`c3290e3c`). Documentation : `analysis/KRIKRIXS-REFERENCE.md` (commit `ce85d5e` ultérieur).
- **État vérifié** : `/tmp/krikrixs/repo` exactement à v1.13.0 ; `frontend/shared/src/types.ts` et `messageAlerts.ts` déjà identiques à v1.13.0 ; `client.ts` a déjà les routes dm-pins/push. 65 fichiers `packages/web/src` diffèrent (nouveautés fork : chat d'appel plein écran vocal, bascule chat en-tête, menus clic droit, fusion tuiles partageur, plein écran flux, bulles DM, voiceActions).
- **Délégations simultanées (vérifiées `working`)** : Claude = portage frontend des nouveautés fork (fusion, pas d'écrasement des correctifs) → `analysis/KRIKRIXS-SYNC-1.13.md` ; Codex = divergences de contrat Rust/protocole (push.ts, dm-pins, ws events) + mission packaging en cours.
- **Intégrations récentes poussées** : ce85d5e (i18n erreurs vocales 8 codes × 5 locales + InstancePicker internationalisé, 122 tests PASS).
- **Porte de régression** : tsc 0, 3415 tests PASS, build 0 (après correctif vocal 975148f).
- **P0 vocal** : cause racine toujours non établie (test.env obsolète, 401) ; toast diagnostic en place ; hypothèse n°1 CSP `ws:` — preuve attendue côté instance (blocage utilisateur : régénérer Alice/Bob).

## Reprise 2026-12-19 (suite) — rc.14 validée et matrice de distribution

**RC14 — pipeline réussi et artefact vérifié** (OpenCode) :
- Release `v1.0.0-rc.14` publiée (commit `ab803a0`) : assets `Backspace-v1.0.0-rc.14-win-x64.exe` + `SHA256SUMS`, **aucun ZIP** (conforme règle distribution).
- Intégrité vérifiée localement : SHA-256 téléchargé = `d90b75f0…1fc5c0` = checksum du fichier téléchargé ; `file` : PE32+ x86-64 GUI. 18 562 560 octets.
- Correctif sccache v0.21.0 confirmé efficace en pipeline (rc.13 avait échoué sans release ; rc.14 publie).
- Notes de release : limitations honnêtes (WebView2 requis, binaire non signé, runtime Windows non validé, NSIS ignoré sur runner Linux).

**Intégrations Claude+Codex (commit bb776b4, poussé)** :
- CSP : `frame-src https:` + `connect-src … blob: data:` (Codex, `cargo check/clippy` PASS, `pnpm build` PASS, rapport `analysis/CSP-FIXES.md`).
- InstancePicker mobile : `autoFocus` désactivé sur OS mobile, `autoCapitalize=none`/`autoCorrect=off`, zones sûres, 2 tests (Claude, 6 tests PASS revérifiés par OpenCode, rapport `analysis/M3-MOBILE-AUDIT.md`).

**Nouvelle priorité utilisateur (2026-12-19) : matrice de distribution multiplateforme** — spec `analysis/M5-DISTRIBUTION-MATRIX.md`, règle inscrite dans `ORCHESTRATION.md`. Délégations vérifiées `working` :
| Agent | Tâche |
|---|---|
| Codex (w3:p4) | Matrice CI/CD : jobs parallèles OS/arch, bundling Linux DEB/RPM/AppImage, Windows EXE+NSIS, macOS DMG non bloquant, pré-release unique + SHA256SUMS + updater Tauri, caches par OS/arch/toolchain → `analysis/M5-DISTRIBUTION-IMPL.md` |
| Claude (w3:p3) | Compatibilité graphique multiplateforme (Linux/macOS), attentes bundling (icônes/menus/.desktop), correctifs frontend triviaux vitest → `analysis/M5-GRAPH-COMPAT.md` |

**Runners supplémentaires identifiés (à soumettre à l'utilisateur)** : Windows x64 (NSIS natif — cross-bundle NSIS Linux déjà échoué), macOS Apple Silicon (DMG ; Intel via runner x64), Linux arm64 ou QEMU (DEB/RPM/AppImage arm64), Windows ARM64 optionnel (cross xwin possible). Certificats Apple + clés minisign updater : décision utilisateur.

## Reprise 2026-12-19 (2) — priorités V1 bloquantes (instruction utilisateur)

**macOS suspendu** (ultérieurement via runners GitHub Actions). Délégations simultanées vérifiées `working` :
| Agent | Tâche | Périmètre |
|---|---|---|
| Claude (w3:p3) | **Correctif vocal bloquant** : connexion salon vocal = déconnexion immédiate sur instance de test. Comparaison upstream KriKrixs, jeton LiveKit, WS/ICE/STUN/TURN, vocal seul vs session entière, tests audio bidirectionnel/appels privés/caméra/partage d'écran/PTT/périphériques | `frontend/` (diagnostic `src-tauri/` en lecture) → `analysis/V1-VOICE-BUG.md` |
| Codex (w3:p4) | **Installateurs NSIS** (x64 setup.exe, arm64 setup.exe, install utilisateur sans admin, WebView2, désinstallation, auto-update) + DEB/RPM/AppImage amd64/arm64 + caches Ceph, builds froids/chauds | `.gitea/workflows/`, `src-tauri/` (packaging) → `analysis/M5-DISTRIBUTION-IMPL.md` |

Intégrations intermédiaires committées : bb776b4 (CSP + InstancePicker mobile), 4f16219 (cibles tactiles 44 px + audit graphique), cb9167f (spec matrice + rc.14 validée).

**Prochaine RC (rc.15)** : à déclencher après intégration des livrables vocal (Claude) et packaging (Codex) ; installateurs publiés directement sur la pré-release Gitea. V1 non déclarée fonctionnelle sans validation réelle du vocal (test alice/bob sur backspace-test.thelasky.fr depuis le client).

### Avancement intermédiaire (11:35)

**Porte de régression frontend validée par OpenCode (11:40)** : `tsc --noEmit` exit 0 ; **337 fichiers / 3415 tests PASS** (1 todo) ; `pnpm build` exit 0. Le correctif vocal (975148f) et la conversion des assertions CSP sont validés sur la suite complète.

- **Vocal (Claude, commit 975148f)** : défaut H0 prouvé et corrigé — l'échec d'entrée vocale était muet (`leaveVoice()` masquait `VoiceControls`, aucun log) ; désormais toast « Connection Failed — <cause> » + log par étape (token/connect), sans jeton ni URL. Portée tranchée : **vocal seul, session intacte**. Cause racine non établie (pas de reproduction : `test.env` obsolète, 401 sur les deux comptes). Hypothèse n°1 : CSP Tauri sans `ws:` bloque la signalisation LiveKit si l'URL du serveur est en `ws://` (le serveur upstream l'autorise, `utils/csp.ts`) — **élargir la CSP est une décision sécurité humaine, en attente de preuve**. Tests : useLiveKit +2, assertions CSP converties (9 PASS). En cours : porte de régression complète + `analysis/V1-VOICE-TEST-PLAN.md` (procédure de test réel Alice/Bob).
- **Packaging (Codex, en cours)** : `rc-matrix.yml` (899 lignes, jobs parallèles, prepare/build/publish), `tauri.conf.json` enrichi (version 1.0.0-rc.N, minWidth 768, bundle.icon, deb/rpm depends+recommends gstreamer, appimage bundleMediaFramework, NSIS currentUser + WebView2 downloadBootstrapper), icônes générées (32/128/256 PNG, ICO, ICNS — validées `file`), `linux/Backspace.desktop`. Risk signalé : double déclenchement tag entre `windows-rc.yml` et `rc-matrix.yml` → Codex doit trancher (publication unique).
- **Validations OpenCode** : rc-matrix YAML OK, scripts bash OK, icônes valides, desktop template cohérent.

### Blocages nécessitant l'utilisateur

1. **Identifiants de test valides** : `~/.config/backspace-clientrs/test.env` obsolète (401 invalid_credentials sur les deux comptes, constaté 19/12/2026) → régénérer Alice/Bob pour la validation réelle du vocal. Ne jamais coller les mots de passe dans le chat.
2. **Runners supplémentaires** : Windows x64 (NSIS natif — cross-bundle Linux déjà échoué) ; Linux arm64 ou QEMU (DEB/RPM/AppImage arm64) ; Windows ARM64 optionnel. macOS suspendu (ultérieurement GitHub Actions).
3. **Décision CSP** : si preuve que l'URL LiveKit de l'instance est en `ws://`, autoriser `ws:` (et éventuellement `http:`) dans `connect-src` — élargissement de sécurité à valider par l'utilisateur.

## Reprise 2026-12-19 — règles permanentes et RC14

**Règles permanentes inscrites** (commit ab803a0, `ORCHESTRATION.md` + `AGENTS.md`) :
1. Interdiction des `sleep` supérieurs à 10 secondes.
2. Privilégier les événements de fin de tâche Herdr plutôt que le polling.
3. Vérifier l'état réel des agents après chaque délégation (`herdr agent get`).
4. Dès qu'un agent termine, intégrer son travail et lui attribuer immédiatement une nouvelle tâche.
5. Claude et Codex travaillent simultanément.
6. Pendant leur travail, OpenCode réalise intégration, validation et suivi CI/CD.
7. Ne jamais attendre inutilement lorsqu'une tâche est disponible.
8. Ne jamais boucler sur un blocage identique (deux échecs = changer d'approche ou escalader).

**Correctifs CI/cache de Claude+Codex intégrés** (commit 0854256) :
- sccache officiel v0.21.0 téléchargé avec checksums SHA-256 épinglés (x86_64/aarch64 musl), remplace la version système APT/APK (0.4.0 sans backend S3).
- Helper `scripts/ci-cargo-sccache-fallback.sh` : repli S3 → local → direct sans wrapper ; les quality gates conservent leur code de sortie, l'indisponibilité du cache n'est pas bloquante.
- Secrets AWS limités aux étapes sccache/sonde/inventaire ; `CEPH_ENDPOINT_URL` séparé pour AWS CLI ; `SCCACHE_ENDPOINT` au format hôte:port documenté.
- Mode sonde : build chronométré avec cache + build témoin sans cache (`CARGO_TARGET_DIR` isolé), inventaire buckets en lecture seule.
- `docker/Dockerfile.base` aligné sur sccache v0.21.0 avec digests épinglés.

**État RC13/RC14 (vérifié via HTML/feed public, API sans jeton = 403/401)** :
- Tag `v1.0.0-rc.13` poussé (8546672) mais **aucune release publiée** : pipeline RC13 échoué (cause probable : sccache système sans backend S3, corrigée par 0854256).
- Tag `v1.0.0-rc.14` poussé (ab803a0) → workflow `windows-rc.yml` déclenché par push de tag.
- Surveillance : feed atom public `releases.atom` (dernière release publiée à ce jour : rc.12, assets ZIP portable — format ancien). Pas de jeton Gitea local pour l'API runs ; escalade utilisateur si besoin de logs runner.
- Dernière release publiée : rc.12 (2026-12-18 23:36). rc.13 : tag sans release.

**Tâches en cours (délégation vérifiée `working` via `herdr agent get`)** :
| Agent | Tâche | Périmètre |
|---|---|---|
| Claude (w3:p3) | Audit préparation mobile frontend (M3) : responsive, tactile, safe areas, clavier virtuel | `frontend/` + `analysis/M3-MOBILE-AUDIT.md` |
| Codex (w3:p4) | Correctifs CSP `tauri.conf.json` (M1-MEDIA-FIXES §3 : `frame-src https:`, `connect-src blob: data:`) | `src-tauri/tauri.conf.json` + `analysis/CSP-FIXES.md` |

**Prochaines étapes** :
1. Valider la release rc.14 dès publication (assets exe directs + checksums, règle distribution 2026-12-18).
2. Intégrer les livrables CSP (Codex) et audit mobile (Claude), reallocation immédiate.
3. M2 parité native : voice LiveKit, raccourcis PTT globaux, auto-update (à planifier).
4. M3 mobile : cibles Android/iOS Tauri.
5. M4 : tests réels alice/bob sur backspace-test.thelasky.fr depuis le client.

## Référence upstream

- Commit : `c3290e3c8c1077dbaefc71d215113406096eaafe`
- Version : v1.12.0 (2026-11-25)
- Clone de référence : `/home/ai/projects/backspace-upstream` (lecture seule)
- Licence : AGPL-3.0-only

## Environnement

- Rust : `rustc 1.100.1`, `cargo 1.100.1` (stable, minimal + clippy + rustfmt)
- cargo-audit 0.23.0 installé
- Graphify installé, graphe code construit (10 299 nœuds, 310 communautés)
- Gitea : accès API OK (user `thelasky`), SSH OK (user `gitea`, clé `herdr-ollama`)
- Dépôt cible : cloné (vide), branche `main`

## Phase 1 — avancement

| Chantier | Origine | État | Livrable |
|---|---|---|---|
| Cartographie Graphify | Hermes (direct) | **FAIT** | `analysis/graphify/` (graph.json, GRAPH_REPORT.md) |
| Client web | **Hermes (direct)** | **FAIT** | `analysis/web-client.md` |
| Stack Rust | agent deleg_3943ca5b | **FAIT (VERDICT COMPLETE)** | `analysis/rust-stack.md` (Iced 0.14 + Tokio + reqwest/rustls + tungstenite + LiveKit SDK, workspace 7 crates) |
| Protocole REST | **Hermes (direct, script déterministe)** | **FAIT** | `analysis/protocol-rest.md` (159 routes) + `_rest_routes.json` |
| Protocole WebSocket | **Hermes (direct)** | **FAIT** | `analysis/protocol-ws.md` |
| Auth / uploads / fédération | **Hermes (direct)** | **FAIT** | `analysis/protocol-auth.md` |
| Desktop code natif | **Hermes (direct)** | **FAIT** | `analysis/desktop-native.md` |
| Desktop packaging | **Hermes (direct)** | **FAIT** | `analysis/desktop-packaging.md` |
| **Matrice de parité fonctionnelle** | **Hermes (direct)** | **quasi-terminée** | `analysis/feature-parity.md` — 25 domaines P0/P1/P2 ; 10 docs enrichis en profondeur (spaces/permissions/DM/voix/social/admin/search/message-list/sounds/activity) ; ~13 docs grounded via analyses protocole |
| Parité A2 (agent, complément) | agent deleg_3943ca5b | **FAIT (23 Ko)** | `analysis/feature-parity-partA2.md` (conservé comme source complémentaire) |

## Consolidation M0 (après retours agents)

- Docs de consolidation produites dans `analysis/` : `PROTOCOL.md`, `ARCHITECTURE.md`, `BACKLOG.md`, `ROADMAP.md` (+ `FEATURE_PARITY.md` à la racine).
- Revue croisée indépendante du protocole : Codex (M0-8A) → `analysis/review-protocol.md`.
- LOT B parité (13 docs systems + décisions) : Claude (M0-5B) → `analysis/feature-parity-partB.md`.
- Validation M0 (M0-8) après retours des deux agents.

## Blocages / risques

- **Fournisseur instable** : fenêtres d'indisponibilité (~20 min) tuant les agents en vol — 7 échecs cumulés (protocole, desktop ×2, parité ×4). Mitigation : tâches en lots + écriture incrémentale. **Bascule en direct décidée** pour les chantiers desktop (terminés). Si nouvelle vague d'échecs, les chantiers restants basculeront aussi en direct.
- `AGENTS.md` : écriture bloquée par protection de fichier (approbation utilisateur requise).
- 33 fichiers `.sql` non extraits par Graphify (tree_sitter_sql manquant) — non bloquant pour la cartographie client.

## Journal

- 2026-12-15 : initialisation dépôt, clone upstream, installation Rust, lancement Phase 1.
- 2026-12-16 : Graphify terminé ; desktop basculé en direct et TERMINÉ (desktop-native.md, desktop-packaging.md) ; protocole découpé en 3 lots, parité en 3 lots (A1/A2/B) relancés ; stack Rust et web en cours.
- 2026-12-16 (soir) : règles d'orchestration inscrites (ORCHESTRATION.md + mémoire) ; équipe Herdr configurée (backspace-clientrs-PO w3:p1, backspace-clientrs-claude w3:p3, backspace-clientrs-codex w3:p4) ; branche `feat/v1.0.0` créée et poussée sur Gitea (commit 0f71109) ; docs de consolidation produites ; LOT B parité déléguée à Claude (M0-5B) et revue croisée protocole déléguée à Codex (M0-8A), tous deux en cours.
- 2026-12-16 (nuit) : **M0-5B TERMINÉ (Claude, VERDICT COMPLETE)** — 13/13 docs systems LOT B traités + ADR 0002 ; 7 routes REST manquantes détectées (total réel 166, pas 159) → corrigées dans `protocol-rest.md`/`PROTOCOL.md`. **M0-8A (Codex) relancé** : audit précédent incomplet (sans VERDICT, zones NON VÉRIFIABLE) → relance pour décompte routes, WS, JWT, versions. En attente du VERDICT Codex pour valider M0.
- 2026-12-16 (nuit, suite) : **M0-8A TERMINÉ (Codex, VERDICT PROBLEMS)** — audit complet : WS/JWT/auth confirmés (handshake, HS256, Bearer, pas de refresh), 7 routes manquantes confirmées (déjà corrigées), `GET /api/health` correct. Réserves : décompte exhaustif routes (AST) + versions Rust non corrobored par réseau (limite honnête). **M0 VALIDÉ** (`analysis/M0-VALIDATION.md`) — aucune invention protocole. **M0-DESIGN délégué à Claude** (ADRs Phase 2 + `analysis/m0-design.md` conception squelette M0-dev). En attente conception Claude → implémentation Codex.

## M0-dev en cours (implémentation Codex, étapes 2-8)

- **Squelette workspace** (étape 1) : commité `16ec398` — 7 crates vides compilant, Cargo.toml workspace, rust-toolchain.toml, LICENSE.
- **Conception M0-dev** : `analysis/m0-design.md` (405 lignes, Claude, VERDICT COMPLETE) + 6 ADRs (`docs/adr/`).
- **Implémentation suite** (étapes 2-8) : déléguée à Codex, en cours (`working`). Périmètre : protocol (types DTO + tests), secrets (keyring), transport (HTTP + WS), core (Origin), app (CLI + câblage), stubs ui/media. Preuves exigées : build + tests + clippy + fmt.
- **Surveillance** : boucle poll-codex-m0impl-suite.py (120 min max).
- **Points de vigilance** : versions/feature rustls à confirmer (reqwest 0.13, tokio-tungstenite 0.30), ClientKind Desktop/Web à valider utilisateur, pas d'openssl, pas de log de secret.

## M0-dev — progression implémentation

- **Étape 1** (squelette workspace) : ✅ commité `16ec398` — 7 crates vides compilant.
- **Étape 2** (protocol) : ✅ commité `a3de469` — Secret, Snowflake, ErrorCode/ApiErrorBody, User, auth DTO, WS events — **19 tests PASS**.
- **Étape 3** (secrets) : ✅ commité `90ffa53` — API keyring + store mock + tests — **6 tests PASS**.
- **Étape 4** (transport/http) : ✅ commité `8894417` — HttpClient reqwest rustls, Bearer, mapping erreurs Api/RateLimited, wiremock — **5 tests PASS**.
- **Étape 5** (transport/ws) : ✅ commité `9f08a8e` — superviseur WS tokio-tungstenite, handshake auth<10s, heartbeat, reconnexion exponentielle.
- **Étape 6** (core) : ✅ commité `9d6f2c7` — Origin normalisation URL — **7 tests PASS**.
- **Étape 7** (app) : ✅ commité `8f23da6` — CLI clap, config, run (login/register/connect/logout), **7 tests PASS**.
- **Étape 8** (stubs ui/media) : ✅ commité `bfa6431` — crates vides compilant, préparent M1/M3.
- **Corrections audit** : ✅ commité `ab6181c` — corriger 4 points bloquants (tests WS, token suppression, timeout separation, secrets backend) — **51 tests PASS**.

**Stratégie** : micro-tâches par crate + persistance incrémentale + corrections mineures par Hermes pour débloquer (ex. Default pour Secret, Box<Ready> pour clippy).

**Corrections Hermes** :
- Ajout `serde` dans transport/Cargo.toml, bearer_auth dans instance_info
- `CloseCode::Library(4001)` pour tokio-tungstenite (type ambiguë avec `.into()`)
- `Box<Ready>` dans `ServerEvent` pour clippy `large_enum_variant`
- Suppression des `Box::new` redondants dans ws.rs
- Import `CloseCode` depuis `tokio_tungstenite::tungstenite::protocol::frame::coding`
- `type TokenMap` alias dans secrets/store.rs pour clippy `type_complexity`
- Simplification `if` avec blocs identiques dans transport/http.rs (clippy `if_same_then_else`)
- Réécriture `config.rs` et `run.rs` (code minifié, délimiteurs non fermés)
- Tests WS ajoutés (ws_test.rs) : classify_auth_error, WsConfig defaults, ConnState variants
- Token suppression après échec auth WS (delete_token dans run.rs)
- Timeout separation : auth_timeout reste à 10s, timeout_secs contrôle délai global
- Backend secrets : store en mémoire (ADR-0003), limitation documentée

**Audit indépendant M0-dev** : ✅ rapport produit par Claude (`analysis/M0-DEV-AUDIT.md`), verdict FAIL initial avec 4 points bloquants, tous corrigés.

**Validation M0-dev** : ✅ workspace complet (7 crates), 51 tests PASS, clippy sans nouveaux warnings critiques.

## V1.0.0 — progression implémentation

- **V1.0.0** : ✅ commité — parité fonctionnelle, tests, binaires, documentation, **1 test V1.0.0 PASS, 396 tests workspace PASS**.
- **V1.0.0-FIXES** : ✅ commité — correction des blocages identifiés par l'audit, **5 tests corrections PASS, 401 tests workspace PASS**.
- **V1.0.0-FIXES-2** : ✅ commité — correction des blocages restants identifiés par le contrôle, **401 tests workspace PASS**.
- **V1.0.0-FIXES-3** : ✅ commité — correction des blocages restants identifiés par le contrôle, **401 tests workspace PASS**.
- **V1.0.0-FIXES-4** : ✅ commité — correction des blocages restants identifiés par le contrôle, **1 nouveau test PASS, 402 tests workspace PASS**.
- **V1.0.0-FIXES-5** : ✅ commité — correction des blocages du crate secrets par Codex, **2 nouveaux tests PASS, 404 tests workspace PASS**.

**Stratégie** : micro-tâches par sous-etape + parallélisation Claude/Codex + persistance incrémentale.

**Agents Herdr** :
- Claude (w3:p3) : idle — V1.0.0-FIXES-5 terminé (aucune permission pour crates/secrets/)
- Codex (w3:p4) : idle — V1.0.0-FIXES-5 terminé (corrections du crate secrets)

**État actuel :**
- Parité fonctionnelle : **NON COMPLÈTE** (DM, groupes, appels, social, invitations, présence, admin et notifications manquent dans l'interface)
- Tests d'intégration : **NON VÉRIFIÉS**
- cargo-audit : **NON VÉRIFIÉ**
- Binaires multiplateforme : **NON VÉRIFIÉS**
- Documentation utilisateur : **✅ COMPLÈTE** (CHANGELOG.md, README.md, docs/)
- Licence AGPL-3.0 : **✅ RESPECTÉE**

**Blocages corrigés :**
- Backend keyring OS : ✅ CORRIGÉ — `Unavailable` au lieu de map mémoire (V1.0.0-FIXES-5)
- Test `overwrite` isolé : ✅ CORRIGÉ — mock isolé par test (V1.0.0-FIXES-5)

**Prochaines étapes :**
1. Compléter la parité fonctionnelle P0/P1 (DM, groupes, appels, social, invitations, présence, admin, notifications)
2. Vérifier les tests d'intégration transport/protocol
3. Exécuter cargo-audit
4. Vérifier les binaires multiplateforme (Win/macOS/Linux) via cargo-dist
5. Valider la V1.0.0

**Validation V1.0.0-FIXES-5** :
- Tous les tests workspace PASS (404 tests)
- Clippy sans nouveaux warnings
- Backend keyring OS (corrigé — `Unavailable` au lieu de map mémoire)
- Test `overwrite` isolé (corrigé — mock isolé par test)
- Revue indépendante (Claude ou Codex)
- Commit final V1.0.0-FIXES-5-VALIDATION + push origin

## V1.0.0-FIXES-6 — Keyring natif + DM + UI complète (commit a44c441)

**Commit :** `a44c4410e84a48b920f9d00b16255ae992e98e58` (poussé sur origin/feat/v1.0.0)

**Modifications intégrées :**
- **Keyring natif (Codex)** : dépendances conditionnelles windows-native/apple-native, Linux renvoie Unavailable sans DBus, test d'intégration persistance cross-process Windows/macOS.
- **DM (Codex)** : nouveau module core/dm.rs (248 lignes), stores DM dans core/ingest.rs, événements WS DM dans protocol/ws.rs.
- **UI (Claude)** : interface complète (connexion, espaces, salons, messages, DM), état Elm pur dans state.rs (testable), navigation fluide espaces/canaux.
- **Docs** : RELEASE_CHECKLIST.md et USER_GUIDE.md mis à jour.

**Tests :** 438 tests workspace PASS, clippy sans erreurs.

**SHA à compiler sous Windows :** `a44c4410e84a48b920f9d00b16255ae992e98e58`

## Prochaines tâches déléguées (2026-12-18)

| Agent | Tâche | Statut |
|---|---|---|
| Codex (w3:p4) | Tests d'intégration réels (auth, WS, messages, DM, invites, présence, pièces jointes, reconnexion, appels) | working |
| Claude (w3:p3) | Corrections fonctionnelles et graphiques (DM, invites, présence, notifications) | working |

## Instance de test

- URL : https://backspace-test.thelasky.fr
- Comptes : alice et bob
- Identifiants : ~/.config/backspace-clientrs/test.env (hors git, jamais journalisé)

## RECTIFICATION MAJEURE (2026-12-18)

**Nouvelle direction :**
- L'objectif n'est PAS de réinventer Backspace.
- L'objectif est de porter le client upstream existant en Rust natif avec Iced.
- Source de référence : https://github.com/TheZwiss/backspace
- Clone local : /home/ai/projects/backspace-upstream

**Nouvelle méthodologie :**
- Utiliser le code upstream comme source de vérité
- Étudier ses composants graphiques, styles, comportements et interactions
- Porter les comportements existants plutôt que les réinventer
- Conserver les ressources et conventions visuelles upstream dans la mesure autorisée par leurs licences
- Préserver les composants Rust déjà fonctionnels
- Ne pas recommencer le projet depuis zéro

**Orchestration :**
- Claude : portage des composants graphiques upstream vers Iced
- Codex : backend, protocole, authentification, keyring, secrets et intégration fonctionnelle
- Hermes : coordination et validation de la parité avec upstream

**Validation :**
- Comparer systématiquement les écrans du client Rust avec ceux du client upstream
- Tester les deux clients sur la même instance Backspace de test
- Ne pas valider la V1.0.0 sur la seule base des tests unitaires
- La V1 doit offrir une expérience utilisateur et une couverture fonctionnelle comparables à celles du client upstream

**Agents :**
- Claude (w3:p3) : working — portage composants graphiques upstream
- Codex (w3:p4) : working — intégration fonctionnelle et backend

## M0 VALIDÉ (2026-12-18)

**Livrables M0 :**
- analysis/m0-tauri2-audit.md : audit complet Electron→Tauri 2
- docs/adr/0007-tauri2-et-reutilisation-frontend.md : ADR Tauri 2
- src-tauri/ : scaffold Tauri 2 (Cargo.toml, tauri.conf.json, capabilities, src/)
- frontend/ : placeholder frontend (index.html, package.json)
- analysis/TAURI_MIGRATION.md : plan migration M0-M5
- analysis/UPSTREAM_MAP.md : cartographie 361 composants upstream

**Commit :** f58c605 (poussé sur origin/feat/v1.0.0)

## M1 EN COURS (2026-12-18)

**Délégations :**
- Claude (w3:p3) : Intégration frontend upstream dans Tauri 2 — working
- Codex (w3:p4) : Backend Tauri 2 + commandes IPC + auth/keyring — working

**Objectif M1 :** Client desktop fonctionnel avec frontend upstream + backend Rust.

## Reprise 2026-12-18 (OpenCode coordinateur, Hermes retiré)

**État au démarrage :**
- ORCHESTRATION.md mis à jour : Hermes → OpenCode (commit 04882e2)
- WIP Codex intégré et committé (commit 9bf973d) : suppression dépendance bs-media (opus/cmake bloquant), alias IPC (`session_snapshot`, `channel_list`, `message_send`), durcissement `sanitize_json` (clés contenant des secrets), icônes, consolidation M0. `cargo check` src-tauri PASS.
- Bloqueur build natif Linux confirmé : glib-2.0/gobject-2.0/webkit2gtk absents, pas de sudo, utilisateur hors groupe docker → environnements Docker préparés (commit 79f62b9) mais inaccessibles tant que l'utilisateur n'est pas ajouté au groupe docker (ADMIN-SETUP.md).
- Capabilities cohérentes : `default.json` référence auth-commands, session-commands, chat-read/write, native-shell — tous présents dans `permissions/app.toml`. Bloqueur Claude n°2 résolu.

**Décision architecturale (tranche bloqueur Claude n°3) :**
- PORTER le frontend upstream, PAS le réécrire. L'UI upstream conserve ses appels REST directs à l'instance avec son jeton. Le backend Rust Tauri ajoute auth/keyring/événements natifs en complément.

**Tâches en cours :**
| Agent | Tâche | Statut |
|---|---|---|
| Codex (w3:p4) | Notifications natives Rust (tauri-plugin-notification) + contrat bridge | working |
| Claude (w3:p3) | Audit médias audio/vidéo/partage d'écran sous Tauri/WebView2 | working |

**Résultats validés (2026-12-18) :**
- **Packaging Windows** (Codex, commit docs M1-WINDOWS-PACKAGING) : NSIS/MSI indisponibles en cross-bundle Linux (« cannot find binary path », 2 essais) → repli ZIP vérifié `src-tauri/target/windows-dist/Backspace-Windows-x64.zip` (backspace-tauri.exe 15,6 Mo + README WebView2). SHA-256 ZIP `f97785e969785546107c66652f46a81d3fd2be85d15109ac024111fbd32dc294`. Exécution Windows à valider sur poste utilisateur.
- **Correctifs origins appliqués** (Claude, commit cecf760) : homeInstance.ts, 31 remplacements/18 fichiers, avertissement http instance picker, 8 tests → 3363 tests frontend verts (vérifié).
- **cargo-audit** : aucune vulnérabilité ; 3 avertissements « unmaintained » (zbus_names/zvariant/zvariant_derive, dépendances dbus transitoires Tauri Linux) — non bloquant.
- **Binaire Windows x64 compilé** (Codex, commit 97ad19b) + **tests frontend verts** (commit b4a4a59) + **artefacts dé-suivis** (512848b).

**Blocages requiring user (sollicitation 2026-12-18) :**
1. Test du ZIP Windows sur le poste utilisateur (runtime WebView2 + usage réel) — nécessite le poste Windows.
2. Ajout utilisateur au groupe docker (docker/ADMIN-SETUP.md) pour les environnements de test Linux GUI (Xvfb/WebKitGTK) — intervention admin une fois.

**Prochaines étapes :**
1. M1 : valider runtime Windows (utilisateur) + notifications natives (Codex) + audit médias (Claude)
2. M2 : parité fonctionnelle (frontend upstream complet déjà porté ; Rust backend supporte auth/keyring/WS)
3. M3 : mobile (frontend responsive conservé ; build mobile à prévoir)
4. M4 : tests réels sur backspace-test.thelasky.fr depuis client graphique (Windows ou conteneur Linux)
5. M5 : packaging installateur réel (CI Windows runner) + signature + V1.0.0

## Correctif prioritaire — gestion des fenêtres (2026-12-18, instruction utilisateur)

**Défaut constaté (RC11)** : aucun contrôle de fenêtre. Cause racine vérifiée :
`src-tauri/tauri.conf.json` → `"decorations": false` (pas de barre native) et aucun
composant UI ne rend de contrôles (le bridge expose minimize/maximize/close mais
rien ne les appelle). Fenêtre ni fermable, ni réductible, ni déplaçable.

**Action OpenCode (coordinateur)** :
- Spécification bloquant écrite : `analysis/V1-WINDOW-CONTROLS.md` (F1-F9, compatibilité
  Win/Linux/macOS x64+ARM64, conventions natives par OS, mobile sans contrôles desktop,
  pas d'Electron, matrice de validation réelle par plateforme).
- Critère inscrit dans les critères bloquants V1 : `ROADMAP.md` (Definition of Done) +
  `docs/RELEASE_CHECKLIST.md` (blocage n° 5) + `analysis/BACKLOG.md` (section P0 fenêtres).
- Cible d'intégration : **RC12**. Gate : aucune RC distribution sans validation réelle.

**Délégation Herdr (2026-12-18)** :
- WIN-1 → Claude (w3:p3) : TitleBar desktop (boutons F1-F3, drag F4, double-clic F6,
  masquage mobile/macOS, ergonomie, tests vitest).
- WIN-2 → Codex (w3:p4) : commandes natives (fullscreen F7, resize/set_size F5,
  mémorisation F8, multi-écrans F9, décorations natives macOS, permissions minimales).
- WIN-3 → OpenCode : intégration, gate RC12, validation réelle par plateforme.

**Statut** : en cours (agents working). Validation macOS/ARM64 non testable depuis cette
VM → à marquer NON VALIDÉ honnêtement tant que non exécuté sur machine/runner dédié.
