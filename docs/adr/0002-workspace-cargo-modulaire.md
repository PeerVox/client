# ADR-0002 — Cargo workspace modulaire à 7 crates

## Statut
Proposé

## Contexte
`analysis/rust-stack.md` §9 et `analysis/ARCHITECTURE.md` prévoient `crates/{protocol,core,transport,media,secrets,ui,app}`. Les documents divergent sur le sens des dépendances :
- ARCHITECTURE.md : core→tokio,protocol ; transport→protocol ; ui→core,transport ; app→tous.
- BACKLOG.md (« Notes de dépendances ») : transport→protocol+secrets, core→transport, ui→core+transport.
- rust-stack.md : ui→core←transport/media, `ui` n'appelle jamais `transport` directement (ports/traits).

## Decision
Graphe acyclique, dépendances minimales (KISS/YAGNI) :

| Crate | Rôle | Dépend de |
|---|---|---|
| `protocol` | DTO serde, `ErrorCode`, snowflake ; **aucune I/O** | — |
| `transport` | client REST (reqwest/rustls), superviseur WS (tokio-tungstenite), reconnexion | `protocol` |
| `secrets` | stockage identifiants via keyring OS | — (autonome) |
| `core` | types métier (`Origin`, `Session`), futurs ports/traits (M1+) | `protocol` |
| `media` | voix/vidéo (LiveKit), **isolé** (build libwebrtc lourd) ; stub en M0 | `protocol` (M2+) |
| `ui` | présentation ; stub en M0 | `core`, `protocol` |
| `app` | binaire : config, CLI, câblage, orchestration | toutes |

Règles :
- `transport` ne dépend pas de `secrets` : c'est `app` qui lit le token du keyring et le passe à `transport` (le transport ignore le stockage).
- `ui` n'accède jamais à `transport` : il passe par des ports définis dans `core` (introduits en M1, pas avant — YAGNI).
- `core` ne dépend pas de `transport` (inversion de dépendance via traits quand nécessaire).
- En M0, l'orchestration login→keyring→WS vit dans `app`.
- `ConnState` (watch channel) est défini dans `transport`.
- `[workspace.dependencies]` centralise les versions ; `resolver = "2"`, `edition = "2021"` (ou 2024 si toolchain ≥ 1.85).
- `ui` et `media` n'ont **aucune dépendance lourde** en M0 (ni iced ni livekit).

## Alternatives écartées
- **Crate unique** : compilation monolithique, tests lents, frontières floues.
- **`core` dépend de `transport`** (BACKLOG) : couple la logique métier au réseau, empêche les tests sans I/O.
- **`transport` dépend de `secrets`** : mélange réseau et stockage ; mocks plus lourds.

## Conséquences
- (+) `protocol` testable sans réseau ; `media` n'alourdit pas `cargo test` des autres crates.
- (+) Les écarts entre BACKLOG et ARCHITECTURE sont tranchés ici ; BACKLOG.md devra être aligné (hors périmètre de cette tâche).
- (−) Orchestration dans `app` : à extraire dans `core` dès M1 si elle grossit.
