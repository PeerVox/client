# ADR-0003 — Stockage sécurisé des identifiants

## Statut
Proposé

## Contexte
L'authentification repose sur un JWT HS256 `Authorization: Bearer` (`analysis/protocol-auth.md`). Le client natif n'utilise pas de cookies. Le mot de passe n'est vérifié que par l'instance « home » ; chaque instance distante a son propre secret/jeton (`analysis/client-federation`, ADR upstream 0002). Un token en clair sur disque est inacceptable.

## Decision
- Crate `secrets` basée sur **keyring-core 1.1.0** + stores natifs : `apple-native-keyring-store` (macOS), `windows-native-keyring-store` (Windows), Secret Service / keyutils (Linux).
- API minimale, par **origine d'instance** : `store_token(origin, token)`, `get_token(origin)`, `delete_token(origin)`. Service = `backspace-client`, utilisateur = origine (`''` home ⇒ clé `home`).
- Les appels keyring sont bloquants : ils passent par `tokio::task::spawn_blocking` côté appelant.
- Le mot de passe n'est **jamais** stocké ; seul le JWT l'est. Pas de token dans les logs (type `Secret` à `Debug` masqué).
- TLS : **rustls** uniquement (pas d'OpenSSL).
- Si keyring indisponible (Linux sans Secret Service) : **échec explicite** en M0 avec message clair ; repli fichier chiffré (age/ring) reporté à V1+ avec avertissement utilisateur.
- Aucune télémétrie client (`docs/systems/telemetry.md` upstream).

## Alternatives écartées
- **Fichier de config en clair** : fuite triviale.
- **Fichier chiffré par défaut** : clé à gérer, fausse sécurité ; gardé en repli futur.
- **Crate `keyring` historique** : l'écosystème est passé à `keyring-core` + stores séparés (rust-stack.md).

## Conséquences
- (+) Secrets protégés par la session OS.
- (−) Comportement dépendant de l'OS ; tests via store mock (feature de keyring-core), tests réels manuels.
- (−) Linux headless : pas de keyring ⇒ dégradation à traiter.
- Révocation : un JWT invalidé (changement de mot de passe, compte supprimé) mène à `delete_token` et nouvelle connexion.
