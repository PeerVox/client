# M0 — Conception technique du squelette (à implémenter par Codex)

Date : 16/12/2026 · Branche `feat/v1.0.0` · Upstream de référence : `backspace-upstream@c3290e3c8c1077dbaefc71d215113406096eaafe` (chemins `packages/...` relatifs à ce dépôt).
ADR associés : `docs/adr/0001…0006` (tous « Proposé »). Principes : KISS/YAGNI, M0 minimal, aucun champ inventé.
Les versions pinnées proviennent de `analysis/rust-stack.md` (vérifiées 16/12/2026). **Toute version non listée ici (serde, serde_json, url, base64, wiremock, etc.) doit être résolue par `cargo add` (dernière version stable) et non devinée ; l'indiquer dans le message de commit.**

---

## 1. Structure du workspace

```
backspace-clientrs/
├── Cargo.toml                # [workspace]
├── rust-toolchain.toml       # channel = "stable"
├── LICENSE                   # AGPL-3.0 (ADR-0006)
├── deny.toml                 # (optionnel M0) cargo-deny licences
└── crates/
    ├── protocol/  (lib)  src/{lib.rs, error.rs, snowflake.rs, auth.rs, user.rs, ws.rs}
    ├── transport/ (lib)  src/{lib.rs, error.rs, http.rs, ws.rs, backoff.rs}
    ├── secrets/   (lib)  src/{lib.rs, error.rs}
    ├── core/      (lib)  src/{lib.rs, origin.rs}      # stub : Origin uniquement
    ├── media/     (lib)  src/lib.rs                   # stub vide
    ├── ui/        (lib)  src/lib.rs                   # stub vide
    └── app/       (bin `backspace`) src/{main.rs, config.rs, cli.rs, run.rs}
```
Le `dist.toml` et `.cargo/config.toml` (rustflags livekit) ne sont **pas** créés en M0.

### Cargo.toml racine
```toml
[workspace]
resolver = "2"
members = ["crates/protocol","crates/transport","crates/secrets","crates/core","crates/media","crates/ui","crates/app"]

[workspace.package]
version = "0.0.1"
edition = "2021"
license = "AGPL-3.0-only"
rust-version = "1.85"   # à ajuster si une dépendance l'exige

[workspace.dependencies]
# versions pinnées (rust-stack.md)
tokio              = { version = "1.54", features = ["rt-multi-thread","macros","sync","time","signal"] }
tokio-util         = "0.7"            # CancellationToken ; confirmer par cargo add
reqwest            = { version = "0.13", default-features = false, features = ["json","rustls"] }  # feature TLS : vérifier le nom exact dans 0.13 (cargo add reqwest --features rustls)
tokio-tungstenite  = { version = "0.30", default-features = false, features = ["connect","rustls-tls-webpki-roots"] }  # idem : vérifier les noms de features de 0.30
futures-util       = "0.3"
keyring-core       = "1.1"
serde              = { version = "1", features = ["derive"] }
serde_json         = "1"
thiserror          = "2"
anyhow             = "1"
url                = "2"
clap               = { version = "4", features = ["derive"] }
tracing            = "0.1"
tracing-subscriber = "0.3"
# dev
wiremock           = "0.6"            # dev-dependency transport ; confirmer
tokio-test         = "0.4"            # optionnel

bs-protocol  = { path = "crates/protocol",  package = "backspace-protocol" }
bs-transport = { path = "crates/transport", package = "backspace-transport" }
bs-secrets   = { path = "crates/secrets",   package = "backspace-secrets" }
bs-core      = { path = "crates/core",      package = "backspace-core" }
```
**Nommage** : paquets `backspace-{protocol,transport,secrets,core,media,ui,app}` ; noms de lib (`[lib] name`) `bs_protocol`, `bs_transport`, `bs_secrets`, `bs_core`, `bs_media`, `bs_ui` (évite la collision avec le crate std `core`). Le binaire s'appelle `backspace`.

> Les noms exacts des features `rustls` de reqwest 0.13 / tokio-tungstenite 0.30 n'ont pas été vérifiés hors ligne : Codex doit les confirmer par `cargo add … --features` puis lire la section `[features]` du crate. Exigence ferme : **rustls uniquement, aucune dépendance `openssl`** (contrôle : `cargo tree -i openssl` doit échouer).

### Dépendances par crate
| Crate | [dependencies] | [dev-dependencies] |
|---|---|---|
| protocol | serde, serde_json, thiserror | — |
| transport | protocol, tokio, tokio-util, reqwest, tokio-tungstenite, futures-util, serde_json, thiserror, url, tracing | wiremock, tokio (test-util) |
| secrets | keyring-core, thiserror, + stores natifs en `[target.'cfg(...)'.dependencies]` (macOS : apple-native-keyring-store ; Windows : windows-native-keyring-store ; Linux : store Secret Service/keyutils choisi après lecture de la doc du crate keyring-core 1.1) | keyring-core mock store |
| core | protocol | — |
| media | — | — |
| ui | core, protocol | — |
| app | protocol, transport, secrets, core, tokio, tokio-util, clap, anyhow, tracing, tracing-subscriber, url, serde_json | — |

Contrainte : `media` et `ui` ne tirent **ni iced, ni egui, ni livekit** en M0 (ADR-0001, ADR-0002).

---

## 2. Crate `protocol` (sans I/O)

### 2.1 Snowflake (`snowflake.rs`)
Source : `packages/server/src/utils/snowflake.ts` — 64 bits = 42 bits ms depuis `1704067200000` (2024-01-01T00:00:00Z) + 10 bits worker + 12 bits séquence. Sur le fil : **chaîne décimale**.
```rust
pub const EPOCH_MS: u64 = 1_704_067_200_000;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Snowflake(u64);
impl Snowflake {
    pub fn parse(s: &str) -> Result<Self, SnowflakeError>; // décimal uniquement
    pub fn as_u64(self) -> u64;
    pub fn timestamp_ms(self) -> u64;   // (v >> 22) + EPOCH_MS
}
impl Display / FromStr / Serialize (chaîne) / Deserialize (chaîne)
```
Règle : comparer numériquement (`Ord` sur u64), jamais lexicographiquement. En M0, les champs `id` des DTO restent des `String` (simplicité, aucune conversion forcée) ; `Snowflake` est fourni et testé mais optionnel dans les DTO.

### 2.2 Erreurs (`error.rs`)
Sources : `packages/shared/src/errors.ts:19+` (`ERROR_CODES`, ~231 codes, ajout de codes = pas de rupture), `packages/web/src/api/client.ts:155-200` (`HttpError.fromBody`), `packages/server/src/index.ts:173-179` (429).
Corps d'erreur HTTP :
```json
{ "error": "<texte anglais>", "code": "<ErrorCode?>", "statusCode": 401, "details": {"min": 8}?, "retryAfter": 30? }
```
```rust
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ErrorCode(pub String);          // newtype : tolère les codes inconnus
impl ErrorCode {
    pub const UNAUTHORIZED: &'static str = "unauthorized";
    pub const FORBIDDEN: &'static str = "forbidden";
    pub const VALIDATION_FAILED: &'static str = "validation_failed";
    pub const RATE_LIMITED: &'static str = "rate_limited";
    pub const INVALID_CREDENTIALS: &'static str = "invalid_credentials";
    pub const ACCOUNT_DELETED: &'static str = "account_deleted";
    pub const USERNAME_TAKEN: &'static str = "username_taken";
    pub const REGISTRATION_CLOSED: &'static str = "registration_closed";
    pub const INVITE_REQUIRED: &'static str = "invite_required";
    pub const INVITE_INVALID: &'static str = "invite_invalid";
    pub const FEDERATED_REGISTRATION_CLOSED: &'static str = "federated_registration_closed";
    pub const HOME_INSTANCE_INVALID: &'static str = "home_instance_invalid";
    pub const PASSWORD_TOO_SHORT: &'static str = "password_too_short";
    pub const USERNAME_REQUIRED: &'static str = "username_required";
    pub const PASSWORD_REQUIRED: &'static str = "password_required";
    pub fn as_str(&self) -> &str;
    pub fn is_known(&self) -> bool;        // appartient à la liste de constantes ci-dessus
}
#[derive(Deserialize, Debug, Clone)]
pub struct ApiErrorBody {
    pub error: String,
    #[serde(default)] pub code: Option<ErrorCode>,
    #[serde(default, rename = "statusCode")] pub status_code: Option<u16>,
    #[serde(default)] pub details: Option<std::collections::BTreeMap<String, serde_json::Value>>, // upstream : Record<string,string|number>
    #[serde(default, rename = "retryAfter")] pub retry_after: Option<u64>,
}
impl ApiErrorBody {
    /// Reproduit HttpError.fromBody : le code peut figurer dans `code` OU dans `error`
    /// (client.ts:155-200) ; ne retourner que les codes connus (is_known) pour qu'un pair
    /// ne puisse pas injecter une clé arbitraire.
    pub fn known_code(&self) -> Option<&ErrorCode>;
}
```
Les 15 constantes ci-dessus ont été vérifiées présentes dans `errors.ts` (14 premières lors de la phase de lecture ; Codex doit re-grepper `errors.ts` avant de coder et **retirer toute constante absente**).
**Mise en garde** : `known_code()` filtre sur la liste M0 seulement ; les autres codes sont conservés en `code` brut pour affichage/log, jamais utilisés comme clé de traduction.

### 2.3 Auth et utilisateur (`auth.rs`, `user.rs`)
Sources : `packages/shared/src/types.ts:845-853` (RegisterRequest), `:855-858` (LoginRequest), `:860-863` (AuthResponse), `:14-52` (User).
```rust
#[derive(Serialize, Debug)]
pub struct LoginRequest { pub username: String, pub password: String }          // password : type Secret (Debug masqué)
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub username: String, pub password: String,
    #[serde(skip_serializing_if="Option::is_none")] pub display_name: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub avatar_color: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub home_instance: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub home_user_id: Option<String>,
    #[serde(skip_serializing_if="Option::is_none")] pub invite_token: Option<String>,
}
#[derive(Deserialize, Debug)]
pub struct AuthResponse { pub token: String, pub user: User }
```
`token` : encapsuler dans `Secret<String>` (Debug = `***`) défini dans `protocol` (`pub struct Secret<T>(T)` avec `expose() -> &T`).

`User` (camelCase, tous les champs non listés comme requis sont `#[serde(default)]`; **aucun `deny_unknown_fields`** — le serveur ajoute des champs) :
| Champ JSON | Type Rust | Obligatoire |
|---|---|---|
| `id` | `String` | oui |
| `username` | `String` | oui |
| `displayName` | `Option<String>` | non (null/absent) |
| `avatar`, `banner`, `accentColor`, `bio`, `customStatus` | `Option<String>` | non |
| `avatarColor` | `Option<String>` (valeurs : mint, sky, lavender, coral, rose, teal, amber ; ne pas contraindre en M0) | non |
| `status` | `String` (online/idle/dnd/offline ; enum à tolérance `Other(String)` possible en M1) | oui (`#[serde(default)]` conseillé) |
| `isAdmin` | `bool` | `default` |
| `isDeleted`, `discoverable`, `showActivity`, `federationHomeOrphaned` | `Option<bool>` | non |
| `profileUpdatedAt` | `Option<serde_json::Value>` (type exact non vérifié) | non |
| `createdAt` | `i64` (ms) | `default` |
| `homeInstance`, `homeUserId`, `detachedHomeInstance` | `Option<String>` | non |
| `replicatedInstances` | `Vec<ReplicatedInstance { origin: String, username: String, domain: Option<String> }>` | `default` |

Codex doit relire `types.ts:14-52` avant de figer ; en cas d'écart, **types.ts fait foi**.

### 2.4 Événements WS minimaux (`ws.rs`)
Sources : `types.ts:695` (ClientEvent `auth`), `:722`/`:830` (ping/pong), `:739` (ready), `:837` (error) ; `packages/server/src/ws/handler.ts:2029-2084,2131-2132`.
```rust
#[derive(Serialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ClientEvent {
    Auth { token: String, #[serde(skip_serializing_if="Option::is_none")] client: Option<ClientKind> },
    Ping,
}
#[derive(Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ClientKind { Web, Desktop, Mobile }   // inconnu côté serveur => 'web' (telemetry/activity.ts:8-12)

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ServerEvent {
    Ready(Box<Ready>),
    Pong,
    Error(WsError),
    #[serde(other)] Unknown,         // tous les autres événements ignorés en M0
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    pub user: User,
    pub spaces: Vec<serde_json::Value>,        // SpaceWithChannelsAndMembers : typé en M1
    pub dm_channels: Vec<serde_json::Value>,   // DmChannel : typé en M1
    #[serde(flatten)] pub extra: serde_json::Map<String, serde_json::Value>, // folders, spaceLayout, layoutUpdatedAt, unreadCounts, readStates, activeCalls, … conservés bruts
}
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct WsError { pub message: String, #[serde(default)] pub code: Option<ErrorCode>,
    #[serde(default)] pub details: Option<BTreeMap<String, Value>>, #[serde(default)] pub dm_channel_id: Option<String> }
```
**Attention serde** : `#[serde(other)]` n'est pas combinable avec des variantes à données sur un enum *internally tagged* selon la version ; si le compilateur refuse, désérialiser d'abord en `serde_json::Value`, lire `type`, puis dispatcher manuellement (solution de repli à documenter dans le code). Autre piège : `#[serde(flatten)]` avec `rename_all` — couvrir par un test.
Valeur `client` annoncée par l'app M0 : **`desktop`** (décision humaine à confirmer ; ADR : `ClientKind` fermé).
Messages d'erreur WS d'auth (textes serveur, `handler.ts:2025-2084`) : `Authentication timeout`, `Invalid JSON`, `First message must be auth`, `This account has been deleted`, `Token has been revoked`, `Invalid token` ; le serveur ferme ensuite le socket. Ces textes ne portent **pas** de `code` : le client les classe par `message` (fragile, voir §8).

---

## 3. Crate `transport`

### 3.1 Erreurs (`error.rs`)
```rust
#[derive(thiserror::Error, Debug)]
pub enum TransportError {
    #[error("réseau : {0}")]            Network(String),              // reqwest/tungstenite (message sans secret)
    #[error("réponse invalide : {0}")]  Decode(String),
    #[error("API {status} {code:?} : {message}")]
    Api { status: u16, code: Option<ErrorCode>, message: String, details: Option<BTreeMap<String, Value>> },
    #[error("limite de débit, réessayer dans {retry_after}s")]
    RateLimited { retry_after: u64 },                                   // retryAfter corps → en-tête Retry-After → 60 (client.ts RateLimitError)
    #[error("authentification WS refusée : {0}")] AuthRejected(String), // Invalid token / revoked / deleted
    #[error("délai dépassé")]           Timeout,
    #[error("connexion fermée")]        Closed,
}
```
Mapping HTTP : status 429 ⇒ `RateLimited` ; autre status ≥ 400 ⇒ parse `ApiErrorBody` (si le corps n'est pas du JSON : `Api{code:None, message: statut texte}`) ⇒ `Api`.

### 3.2 Client REST (`http.rs`)
```rust
pub struct HttpClient { /* reqwest::Client, base: Url, token: Option<Secret<String>> */ }
impl HttpClient {
    pub fn new(base_url: &str, user_agent: &str) -> Result<Self, TransportError>;  // https obligatoire sauf localhost/127.0.0.1 (tests) ; timeout 30 s ; User-Agent générique "backspace-client/<version>" (jamais de donnée perso)
    pub fn with_token(&self, token: Secret<String>) -> Self;
    pub async fn login(&self, req: &LoginRequest) -> Result<AuthResponse, TransportError>;       // POST /api/auth/login
    pub async fn register(&self, req: &RegisterRequest) -> Result<AuthResponse, TransportError>; // POST /api/auth/register (201)
    pub async fn instance_info(&self) -> Result<serde_json::Value, TransportError>;               // GET /api/instance/info (public) — Value brut en M0
}
```
- Pas de cookies (pas de `cookie_store`) ; en-tête `Authorization: Bearer <token>` pour les appels authentifiés (aucun en M0 hors WS, mais le champ est prévu).
- Redirections : désactivées ou limitées (`Policy::limited(3)`) ; ne jamais suivre vers `http://`.
- Routes (sources `analysis/protocol-auth.md`, `server/src/routes/auth.ts:357-474`) : login public, limite 15/2 min/IP ; register public, 10/2 min/IP. `X-Backspace-Paging` non utilisé en M0.

### 3.3 Client WebSocket (`ws.rs`, `backoff.rs`)
```rust
#[derive(Clone, Debug, PartialEq)]
pub enum ConnState { Connecting, Authenticating, Ready, Reconnecting { attempt: u32 }, Closed(CloseReason) }
#[derive(Clone, Debug, PartialEq)]
pub enum CloseReason { Cancelled, AuthFailed(String) }

pub struct WsConfig { pub url: Url /* ws(s)://host/ws, dérivée de la base HTTP */, pub client_kind: ClientKind,
    pub auth_timeout: Duration /* 10 s */, pub heartbeat_interval: Duration /* 15 s */, pub dead_after: Duration /* 45 s */ }

pub struct WsHandle {
    pub state: tokio::sync::watch::Receiver<ConnState>,
    pub events: tokio::sync::mpsc::Receiver<WsMessage>,       // borné 256
    pub cancel: tokio_util::sync::CancellationToken,
    pub join: tokio::task::JoinHandle<()>,
}
pub enum WsMessage { Ready(Box<Ready>) /* émis à chaque (re)connexion */, Event(serde_json::Value) /* autres événements bruts, ignorés par M0 */ }

pub fn spawn_ws(cfg: WsConfig, token: Secret<String>) -> WsHandle;   // lance le superviseur, retourne immédiatement
```
Superviseur (ADR-0004) : boucle `connect → envoyer ClientEvent::Auth{token, client:Some(kind)} immédiatement → attendre Ready (timeout 10 s) → boucle select{ lecture, tick heartbeat → envoyer {"type":"ping"}, détection de mort, cancel } → en cas de fin : backoff`.
- Backoff (`backoff.rs`) : `next(attempt) = min(30 s, 1 s · 2^attempt)` × jitter uniforme ∈ [0,8 ; 1,2] ; `attempt` remis à 0 si `Ready` stable ≥ 30 s. Fonction pure avec source d'aléa injectable (testable).
- Non-reconnexion : message d'erreur WS reçu avant `ready` avec texte `Invalid token`, `Token has been revoked`, `This account has been deleted`, ou close code 4001 ⇒ `Closed(AuthFailed(msg))`. `Authentication timeout`/`Invalid JSON` ⇒ reconnexion.
- Les trames Ping/Pong RFC 6455 sont gérées par tungstenite (répondre aux pings serveur toutes les 30 s) ; le ping applicatif est une trame texte `{"type":"ping"}` ; la réponse `{"type":"pong"}` remet à zéro le détecteur de mort. Toute trame reçue remet aussi à zéro (le serveur compte tout message comme preuve de vie, `handler.ts:2045`).
- Chaque `Ready` reçu **remplace** l'état consommateur (re-sync = snapshot, ADR-0004).
- Le token n'est jamais loggé ; `tracing` interdit d'afficher `Secret`.

---

## 4. Crate `secrets`

```rust
pub struct TokenStore;                          // sans état ; initialise le store par défaut une fois
#[derive(thiserror::Error, Debug)]
pub enum SecretsError { #[error("keyring indisponible : {0}")] Unavailable(String), #[error("erreur keyring : {0}")] Backend(String) }

pub fn init_default_store() -> Result<(), SecretsError>;      // sélectionne le store natif selon cfg(target_os)
pub fn store_token(origin: &str, token: &str) -> Result<(), SecretsError>;
pub fn get_token(origin: &str) -> Result<Option<String>, SecretsError>;   // NoEntry ⇒ Ok(None)
pub fn delete_token(origin: &str) -> Result<(), SecretsError>;            // absence ⇒ Ok(())
```
- Service keyring : `"backspace-client"` ; user : `origin` (home ⇒ `"home"`). Clé jamais dérivée du mot de passe.
- API **synchrone** ; l'appelant utilise `spawn_blocking`. Pour les tests : `pub fn init_mock_store()` (cfg(test) ou feature `mock`) utilisant le store mock fourni par `keyring-core` (à confirmer dans la doc du crate 1.1.0 ; sinon trait `SecretBackend` minimal + implémentation mémoire).
- Backends : macOS `apple-native-keyring-store`, Windows `windows-native-keyring-store`, Linux Secret Service (ADR-0003). Noms/versions exacts à lire dans la doc des crates (non vérifiés ici). Linux sans service ⇒ `Unavailable` ⇒ `app` échoue avec message explicite (pas de repli fichier en M0).

---

## 5. Crate `app` (binaire `backspace`)

### 5.1 CLI (`cli.rs`, clap)
```
backspace login    --instance <URL> --username <NOM> [--password-stdin]   # lit le mot de passe sur stdin ou invite TTY ; jamais en argument
backspace register --instance <URL> --username <NOM> [--invite <TOKEN>] [--password-stdin]
backspace connect  --instance <URL> [--timeout <s>]                       # token du keyring → WS → affiche "ready" puis quitte (ou reste connecté avec --stay)
backspace logout   --instance <URL>                                       # delete_token
```
Le mot de passe ne figure **jamais** dans les arguments (visible via `ps`).

### 5.2 Config (`config.rs`)
Pas de fichier de config en M0 (YAGNI) : l'URL d'instance vient de `--instance` ou de la variable `BACKSPACE_INSTANCE`. Normalisation : parse `Url`, schéma `https` requis (exception : hôte `localhost`/`127.0.0.1` pour l'instance de test), suppression du slash final ; `origin` = chaîne normalisée (le home = origine `""` dans le modèle futur ; en M0 la clé keyring est `home`).
Le token n'est jamais lu depuis l'environnement ni un fichier.

### 5.3 Câblage (`run.rs`)
`main` : init `tracing_subscriber` (niveau via `RUST_LOG`, défaut `info`) → `init_default_store` → parse CLI → dispatch. Codes de sortie : 0 succès, 1 erreur applicative, 2 usage, 3 authentification refusée.

---

## 6. Flux d'authentification M0 (séquence exacte)

1. `HttpClient::new(base)` ; `GET /api/instance/info` (optionnel, journalise `name`/`version`, ne bloque pas).
2. `POST /api/auth/login` `{"username","password"}` → `200 {"token","user"}` (`AuthResponse`). Erreurs : 401 `invalid_credentials`/`account_deleted` ; 429 `RateLimited`.
3. `spawn_blocking(store_token("home", token))` ; en cas d'échec keyring : erreur fatale, **le token n'est pas affiché** (pas de repli en clair).
4. `spawn_ws(cfg, token)` : ouverture `wss://host/ws` → envoi immédiat `{"type":"auth","token":"…","client":"desktop"}` (< 10 s) → réception `{"type":"ready","user":…,"spaces":[…],"dmChannels":[…],…}`.
5. `state` passe `Connecting → Authenticating → Ready` ; `app` affiche `connecté : <username> (N espaces, M DM)` et, en mode `connect` sans `--stay`, annule et attend `join`.
6. Heartbeat : `{"type":"ping"}` toutes les 15 s ; `pong` attendu ; trames RFC 6455 gérées par la lib.
7. Échec WS d'auth ⇒ `Closed(AuthFailed)` ⇒ `delete_token("home")` + message « reconnectez-vous » + code de sortie 3.
8. `connect` sans token en keyring ⇒ erreur « exécuter `backspace login` d'abord » (code 3).
Le statut `online` est fixé par l'auth WS, pas par le login REST (protocol-auth.md) : ne pas s'attendre à `online` après l'étape 2.

---

## 7. Plan de tests et critères d'acceptation

### 7.1 Tests unitaires (`cargo test --workspace`, sans réseau externe)
**protocol**
- Snowflake : parse/format aller-retour ; ordre numérique (`"9" < "10"` en u64 alors que faux en lexicographique) ; `timestamp_ms` d'un id construit à `EPOCH_MS+1000`.
- `ErrorCode` : désérialisation d'un code inconnu OK ; `is_known` vrai pour les 15 constantes ; `known_code()` lit `code` puis `error` ; corps 429 avec `retryAfter`.
- `User` : fixture JSON minimale (id, username, status) et fixture complète (tous champs de la table §2.3) ; champs inconnus tolérés ; `createdAt` absent ⇒ défaut.
- `LoginRequest`/`RegisterRequest` : JSON sérialisé exact (camelCase, champs `None` omis).
- `ClientEvent::Auth` sérialise `{"type":"auth","token":"t","client":"desktop"}` ; `Ping` ⇒ `{"type":"ping"}`.
- `ServerEvent` : `ready` (champs optionnels absents et présents, `extra` conserve `unreadCounts`), `pong`, `error` avec/sans `code`, type inconnu ⇒ `Unknown`.
- `Secret` : `format!("{:?}")` ne contient pas la valeur.

**transport** (`wiremock` pour HTTP ; serveur WS local `tokio-tungstenite::accept_async` sur `127.0.0.1:0`)
- login 200 ⇒ `AuthResponse` ; 401 `invalid_credentials` ⇒ `Api{code=Some}` ; 429 avec corps ⇒ `RateLimited`; 429 sans corps mais en-tête `Retry-After: 7` ⇒ 7 ; sans rien ⇒ 60 ; corps non JSON ⇒ `Api{code:None}`.
- Bearer : requête authentifiée envoie `Authorization: Bearer …`.
- WS : le serveur de test vérifie que le 1er message est `auth` avec le token et `client:"desktop"` ; répond `ready` ⇒ état `Ready`, un `WsMessage::Ready`.
- WS : serveur qui n'envoie jamais `ready` ⇒ timeout 10 s (horloge `tokio::time::pause`) ⇒ reconnexion.
- WS : serveur répondant `{"type":"error","message":"Invalid token"}` puis close ⇒ `Closed(AuthFailed)` sans reconnexion.
- WS : coupure TCP après `ready` ⇒ `Reconnecting{attempt:1}` puis nouveau `auth` et nouveau `Ready`.
- WS : un `ping` applicatif est émis après 15 s (horloge virtuelle) ; absence de toute trame pendant 45 s ⇒ reconnexion.
- Backoff : séquence sans jitter 1,2,4,8,16,30,30 s ; jitter dans [0,8 ; 1,2] ; reset après stabilité.

**secrets** : store/get/delete avec store mock ; `get` d'un token absent ⇒ `None` ; `delete` idempotent ; écrasement ; origines distinctes isolées.

**app** : parsing CLI (clap `try_parse_from`) ; normalisation d'URL (https requis, localhost autorisé, slash final retiré) ; refus de `--password` en argument (l'option n'existe pas).

### 7.2 Tests d'intégration réels (manuels / marqués `#[ignore]`)
Instance de test fournie par l'utilisateur (URL en variable `BACKSPACE_TEST_INSTANCE`, identifiants fournis hors dépôt ; **ne jamais commiter ni logger de secret**) : `backspace login` ⇒ `backspace connect` ⇒ « connecté » ; coupure réseau ⇒ reconnexion observée dans les logs.

### 7.3 Critères d'acceptation M0 (mesurables)
1. `cargo build --workspace` et `cargo test --workspace` : 0 erreur, 0 test en échec.
2. `cargo clippy --workspace --all-targets -- -D warnings` et `cargo fmt --check` propres.
3. `cargo tree -i openssl` : échec (aucune dépendance openssl) ; `cargo tree -p backspace-ui` et `-p backspace-media` : aucune dépendance iced/egui/livekit.
4. Couverture fonctionnelle des tests de §7.1 : chaque puce a ≥ 1 test nommé.
5. Aucun token/mot de passe dans les logs de niveau `trace` d'une session de test (grep sur la sortie).
6. Test réel §7.2 réussi sur l'instance de test **ou** consigné comme « non réalisé » dans `PROGRESS.md` (ne pas déclarer M0 terminé sans preuve).

---

## 8. Étapes d'implémentation ordonnées pour Codex

1. Squelette : `Cargo.toml` racine, 7 crates vides compilant, `rust-toolchain.toml`, `LICENSE`. Vérifier build.
2. `protocol` : `Secret`, `Snowflake`, `ErrorCode`/`ApiErrorBody`, puis `User`, auth DTO, événements WS, avec leurs tests (re-lire `types.ts`/`errors.ts` avant chaque DTO).
3. `secrets` : API + store mock + tests ; puis branchement des stores natifs par `cfg`.
4. `transport/http` : `HttpClient`, mapping d'erreurs, tests wiremock.
5. `transport/backoff` puis `transport/ws` (superviseur) avec serveur WS de test ; tests à horloge virtuelle.
6. `core` : `Origin` seul (newtype + normalisation), tests simples.
7. `app` : CLI, config, câblage (flux §6), codes de sortie, tests.
8. Test réel §7.2 (si instance disponible), mise à jour de `PROGRESS.md` par Hermes (pas par Codex).

### Points de vigilance
- **Pas de commit/push** par Codex : Hermes coordonne. Un fichier = un propriétaire à la fois.
- Versions et noms de features rustls (reqwest 0.13, tokio-tungstenite 0.30), stores natifs keyring : **non vérifiés ici**, à confirmer dans la doc/`Cargo.toml` des crates ; ne rien inventer.
- Les ids restent des chaînes ; comparer en u64.
- Le classement des échecs d'auth WS par texte (`message`) est fragile (pas de `code` côté serveur dans ces cas) : centraliser dans une fonction unique `classify_auth_error` avec tests.
- `ClientKind::Desktop` : valeur à confirmer par l'utilisateur ; sinon `Web`.
- Aucune télémétrie, aucun cookie, aucun log de secret, pas d'openssl.
- `ui`/`media` : stubs ; ne pas anticiper iced/egui (ADR-0001 en attente de spike).
- Rate limits login/register : ne pas boucler sur les erreurs 429 dans les tests réels.
- BACKLOG.md contredit encore ADR-0002 (core→transport) : à aligner par Hermes.
- Vérifier chiffres, références et code avant usage ; toute décision structurante (GUI, licence, auto-update, `ClientKind`) reste humaine ; livrable client : signaler l'assistance IA.

---

VERDICT: COMPLETE (conception prête pour implémentation Codex).
