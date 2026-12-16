# Validation M0 — Analyse et architecture (Phase 1)

Date : 2026-12-16. Validateur : Hermes (PO). Revue indépendante : Codex (M0-8A).

## Périmètre validé

Tous les chantiers d'analyse Phase 1 sont terminés et consolidés :

| Chantier | Livrable | Verdict |
|---|---|---|
| Cartographie Graphify | `analysis/graphify/` | FAIT |
| Client web | `analysis/web-client.md` | FAIT |
| Stack Rust | `analysis/rust-stack.md` | COMPLETE (versions crates.io) |
| Protocole REST | `analysis/protocol-rest.md` (166 routes) + `_rest_routes.json` | FAIT |
| Protocole WebSocket | `analysis/protocol-ws.md` | FAIT |
| Auth / uploads / fédération | `analysis/protocol-auth.md` | FAIT |
| Desktop code natif | `analysis/desktop-native.md` | FAIT |
| Desktop packaging | `analysis/desktop-packaging.md` | FAIT |
| Matrice parité (LOT A) | `analysis/feature-parity.md` + `feature-parity-partA2.md` | COMPLETE (cœur V1 + 10 docs enrichis) |
| Matrice parité (LOT B) | `analysis/feature-parity-partB.md` | COMPLETE (13/13 docs systems + ADR 0002) |
| Consolidation | `analysis/PROTOCOL.md`, `ARCHITECTURE.md`, `BACKLOG.md`, `ROADMAP.md` | FAIT |

## Revue croisée indépendante (Codex M0-8A)

L'audit `analysis/review-protocol.md` a vérifié par échantillonnage (fichier:ligne) :

- **Confirmé** : handshake WS (auth <10s → ready, heartbeat ping/pong), JWT HS256 + Bearer, réponses login/register `{token,user}` sans refresh token, uploads tus Bearer inline, auth des routes échantillonnées (hooks Fastify hérités pris en compte).
- **Écarts confirmés** : 7 routes REST absentes de l'inventaire initial (159) → **corrigées** dans `protocol-rest.md`/`PROTOCOL.md` (total 166). `GET /api/health` (méthode GET, déjà correct dans PROTOCOL.md).
- **Aucune invention de protocole détectée** : toutes les affirmations échantillonnées sont conformes au code upstream.

## Réserves documentées (non bloquantes pour M0)

1. **Décompte exact des routes** : le total 166 est plausible (159 + 7 confirmées individuellement) mais nécessite une extraction AST complète pour être exhaustif. Les 7 routes sont confirmées une par une ; le décompte global textuel (163 déclarations) ne déduplique pas. → Accepté pour M0 ; à affiner si une route suspecte apparaît en implémentation.
2. **Versions Rust non corrobored par cette revue** : l'accès crates.io n'a pas été établi pendant l'audit Codex. `rust-stack.md` les a vérifiées via crates.io le 2026-12-16 (documenté). → Accepté ; re-vérification au premier `cargo build` (M0-dev).
3. **Audit exhaustif toutes routes/fédération/S2S et tous événements WS** : non fait (échantillonnage). → Accepté pour M0 ; la revue croisée Claude↔Codex en implémentation couvrira les契约 utilisés au fur et à mesure.

## Décision

**M0 VALIDÉ** (analyse et architecture). Le protocole est sain (aucune invention), la parité fonctionnelle est cartographiée (LOT A + LOT B complets), l'architecture Rust est définie (workspace 7 crates, versions, risques). Les réserves sont documentées et non bloquantes.

**Passage à M0-dev** : squelette workspace Cargo + transport minimal + auth. Conception technique produite par Claude (`analysis/m0-design.md` + ADRs `docs/adr/`), implémentation par Codex, revue croisée Claude↔Codex.

## Prochaine étape

- Attendre la fin de la conception Claude (M0-DESIGN : ADRs + `analysis/m0-design.md`).
- Puis déléguer l'implémentation du squelette M0-dev à Codex (workspace 7 crates, protocol/transport/secrets/app, auth flux, tests).
- Preuve requise avant validation M0-dev : `cargo build` + `cargo test` verts + connexion réelle à une instance Backspace de test (login → WS ready).

VERDICT: COMPLETE — M0 validé, passage à M0-dev.