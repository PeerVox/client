# SECURITY — Exigences et audits

## Exigences non négociables

- Aucun secret dans le dépôt (pas de tokens, mots de passe, clés dans le code ou les fixtures).
- Aucun contournement des vérifications TLS.
- Gestion sécurisée des identifiants (troussier OS : Keychain / Credential Manager / Secret Service) — jamais de tokens en clair sur disque.
- Respect de la licence AGPL-3.0 et des mentions upstream.
- Pas de mock en production.

## Audit

- `cargo audit` à chaque intégration (advisories RUSTSEC).
- Revue de code sécurité indépendante de l'auteur avant merge.
- Scan des dépendances (cargo-deny à prévoir en M9).

## Surface d'attaque client

- Authentification et stockage de tokens.
- WebSocket / reconnexions (pas de fuite d'infos dans les logs).
- Uploads de fichiers (validation, taille, types).
- Médias (micro/caméra/partage d'écran) : permissions OS explicites.
- Fédération : vérification TLS stricte, pas de bypass.

## Signalement

Toute vulnérabilité découverte est signalée de façon privée (onglet *Security* du dépôt, « Report a vulnerability »), jamais dans une issue publique, et bloque la release concernée.