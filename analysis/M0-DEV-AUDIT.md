# Audit M0-dev — rapport

Date : 17/12/2026 · Branche `feat/v1.0.0` · Dernier commit audité : `bfa6431`
Méthode : commandes relancées (build, test, clippy, `cargo tree`) et relecture du code de `protocol`, `transport`, `core`, `app`, `ui`, `media`. Indépendant des statuts déclarés par les agents.
**Limite** : `crates/secrets` n'a pas pu être lu (règle de refus de l'environnement sur ce chemin, non contournée). Le verdict sur cette crate repose uniquement sur les tests (6 PASS) et des indices indirects.

## 1. Verdict global

**FAIL** — 4 points bloquants (§3). Le squelette compile et les 44 tests passent, mais le superviseur WS n'est pas testé, la règle de suppression du token après échec d'auth n'est pas appliquée, `--timeout` écrase le délai d'auth WS, et le backend keyring réel de `secrets` n'est pas confirmé.

## 2. Vérification par étape et critère

| # | Élément | Résultat | Constat |
|---|---|---|---|
| 1 | Compilation `cargo build --workspace` | OK | 0 erreur ; 2 avertissements de manifeste (dépendances inutilisées) |
| 2 | Tests `cargo test --workspace` | OK | 44 PASS = app 7 + core 7 + protocol 19 + secrets 6 + transport 5 ; 0 échec |
| 3 | `cargo clippy --workspace --all-targets -- -D warnings` | OK | passe ; avertissements `unused_dependencies` : `thiserror` (protocol), `keyring-core` (secrets) |
| 4 | protocol | OK | DTO présents (Secret, Snowflake, ErrorCode, User, auth, événements WS) ; 19 tests PASS |
| 5 | secrets | **Non confirmé** | 6 tests PASS ; `keyring-core` déclarée mais inutilisée, et PROGRESS.md cite `type TokenMap` dans `secrets/store.rs` ⇒ probable store en mémoire sans backend OS (ADR-0003) |
| 6 | transport | **Partiel** | HTTP : 4 tests (wiremock) OK. Backoff : 1 test. **WS : 0 test**. Les « 5 tests » = 4 HTTP + 1 backoff |
| 7 | core | OK | `Origin` + normalisation URL (https requis hors localhost), 7 tests PASS |
| 8 | app | **Partiel** | CLI clap, config et `run` câblés ; 7 tests PASS (CLI/config) ; défauts de comportement (§3) |
| 9 | ui / media | OK | stubs de 1–2 lignes, compilent, aucune dépendance iced/egui/livekit |
| 10 | Pas de stub non implémenté | OK (réserve) | aucun `todo!`/`unimplemented!`/`allow(...)` dans les crates lues ; mais fonctionnalités WS déclarées livrées sans tests |

Contrôle supplémentaire : `cargo tree -i openssl` ne trouve aucun paquet (rustls seul, conforme).
Étapes : 1 squelette OK ; 2 protocol OK ; 3 secrets non confirmé ; 4 transport/http OK ; 5 transport/ws non testé ; 6 core OK ; 7 app partiel ; 8 stubs OK.

## 3. Problèmes

### Bloquants
1. **`transport/ws` sans aucun test** : handshake `auth`→`ready`, heartbeat, reconnexion, non-reconnexion sur `Invalid token` jamais exercés (plan de tests §7.1 de `m0-design.md` non réalisé). PROGRESS.md est par ailleurs périmé (étape 5 encore « en cours »).
2. **Token non supprimé après échec d'auth WS** : `app/src/run.rs` (`connect`) fait `bail!` sur `Closed(AuthFailed)` sans `delete_token` ni code de sortie 3 (flux §6, étape 7).
3. **`--timeout` écrase `auth_timeout`** (`ws_cfg.auth_timeout = Duration::from_secs(timeout_secs)`), alors que le serveur impose 10 s (`handler.ts:2029-2031`). Il faut un délai global distinct.
4. **Backend `secrets` à confirmer** : si le store est en mémoire, le token ne survit pas entre `login` et `connect` et l'exigence keyring OS (ADR-0003) n'est pas tenue. À vérifier manuellement (login puis connect dans deux processus) ou après levée de la règle de refus.

### Importants
5. Backoff sans jitter ni remise à zéro de `attempt` après `ready` stable (ADR-0004) ; le bloc `started.elapsed() >= 30 s` qui renvoie `ConnState::Ready` est redondant ou erroné.
6. `--password-stdin` ignoré : `read_password(_stdin)` lit toujours stdin, sans invite ni masquage.
7. `logout` ignore l'instance : clé keyring codée en dur `"home"` ; l'`Origin` n'est que validée.
8. Échecs `connect_async` silencieux (aucun log) : diagnostic impossible.

### Mineurs
9. Dépendances inutilisées : `thiserror` (protocol), `keyring-core` (secrets).
10. Documentation de crate/API publique absente dans les fichiers lus.
11. Test réel non réalisé (login → WS `ready` sur une instance de test) : à consigner « non réalisé » dans PROGRESS.md ; M0 ne peut pas être déclaré terminé sans cette preuve (critère §7.3.6).

## 4. Recommandations

Pour clore M0 (avant M1) :
- Corriger 1 à 4 ; idéalement aussi 5 à 8.
- Ajouter les tests WS (serveur local `accept_async`, horloge `tokio::time::pause`).
- Réaliser puis consigner le test réel §7.2.
- Mettre à jour PROGRESS.md et aligner BACKLOG.md sur l'ADR-0002.

Pour M1 (une fois M0 validé) :
- Le choix GUI (ADR-0001) reste à trancher : lancer le spike avant d'ajouter une dépendance dans `ui`.
- Typer `spaces`/`dmChannels` de `ready` ; introduire les ports `core` seulement à ce moment (YAGNI).
- Confirmer avec l'utilisateur la valeur `client: desktop`.

Rappel : vérifier chiffres et code avant décision ; la décision de passage à M1 reste humaine.

VERDICT: FAIL — M0-dev non validé (4 points bloquants, voir §3).
