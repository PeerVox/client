# ADR-0004 — Runtime asynchrone, tâches et reconnexion WebSocket

## Statut
Proposé

## Contexte
Le WS `GET /ws` impose : message `auth` dans les **10 s** (sinon fermeture ; `server/src/ws/handler.ts:2029-2031`), réponse `ready`, ping RFC 6455 serveur toutes les 30 s (détection de mort ≈ 65 s, `handler.ts:2171`), `{type:'ping'}` applicatif → `{type:'pong'}` (`handler.ts:2131-2132`), clôture 4001 si compte supprimé. Le client web ping toutes les 15 s.

## Decision
- **Tokio 1.54.2**, `#[tokio::main]` multi-thread dans `app`. Pas d'autre runtime.
- Opérations bloquantes (keyring, plus tard capture) : `spawn_blocking`.
- **Structure des tâches** (par instance, M0 = une seule) : un superviseur `ws_supervisor` (dans `transport`) qui possède la boucle connexion→auth→ready→lecture/écriture, avec `tokio::select!` sur : lecture socket, tick heartbeat (15 s), `CancellationToken` (`tokio-util`), délai d'attente.
- Canaux : `mpsc` (événements serveur vers consommateur, borné, 256) ; `watch<ConnState>` pour l'état (`Connecting | Authenticating | Ready | Reconnecting{attempt} | Closed(reason)`).
- **Reconnexion** : backoff exponentiel 1 s → 30 s, facteur 2, jitter ±20 %, remise à 1 s après un `ready` stable ≥ 30 s. Aucune reconnexion si : token rejeté (`Invalid token`/`revoked`/`deleted`, close 4001) → état `Closed(AuthFailed)`, l'app supprime le token. Reconnexion sinon (réseau, close 1006, timeout pong).
- **Re-sync** : chaque reconnexion rejoue `auth` puis consomme un nouveau `ready` complet, qui **remplace** l'état local (le `ready` est un snapshot) ; pas de reprise d'événements manqués (aucun mécanisme de replay côté serveur documenté).
- Détection de mort côté client : si aucun message ni pong reçu pendant 45 s, fermeture et reconnexion.
- Annulation propre : `CancellationToken` + `JoinHandle` attendus à l'arrêt.

## Alternatives écartées
- **async-std / smol** : écosystème reqwest/tungstenite centré sur Tokio.
- **Reconnexion immédiate sans backoff** : risque de tempête (rate limit 429).
- **Reprise différentielle** : non supportée par le protocole.

## Conséquences
- (+) Un seul modèle de concurrence ; état observable par l'UI.
- (−) Le `ready` complet à chaque reconnexion peut être volumineux ; acceptable en M0.
- Les durées sont des constantes de `transport` (testables avec `tokio::time::pause`).
