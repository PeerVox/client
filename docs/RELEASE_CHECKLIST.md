# V1.0.0 — état réel des critères

Dernière vérification : 17/12/2026, branche `feat/v1.0.0`. Rien n'a été testé contre un vrai
serveur Backspace ; tous les tests sont unitaires ou contre des serveurs simulés (wiremock).

| Critère | État | Preuve / manque |
|---|---|---|
| Tests workspace | ✅ | `cargo test --workspace` : voir `PROGRESS.md` pour le compte à jour. |
| Clippy | ✅ | `cargo clippy --workspace --all-targets -- -D warnings` : 0 erreur. |
| `cargo audit` | ✅ pour les vulnérabilités | 0 vulnérabilité sur 625 dépendances. 7 avertissements : 6 « non maintenu » (`chrono`, `paste`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`) et 1 « unsound » (`lru` 0.16.4, RUSTSEC-2026-0253, correctif ≥ 0.18.2) ; tous transitifs via Iced/wgpu/zbus, aucun correctif possible de notre côté. |
| Tests d'intégration contre un serveur réel | ❌ | Aucun. |
| Binaires Linux | ✅ (x86_64) | `dist build` produit l'archive, SHA-256 valide, le binaire démarre. |
| Binaires macOS / Windows | ❌ | Configurés, jamais construits. |
| Signature des binaires | ❌ | Aucune ; nécessite des certificats (secrets C3) et un choix d'hébergement. |
| Mise à jour automatique | ❌ | Logique de comparaison de versions seulement (`bs_core::update`) ; pas de flux ni d'installation. |
| CI de release | ❌ | dist ne cible que GitHub ; dépôt sur Gitea. |
| Documentation | ✅ | `docs/INSTALL.md`, `docs/USER_GUIDE.md`, `docs/PACKAGING.md`. |
| Licence AGPL-3.0 | ✅ | `LICENSE`, SPDX, mention d'upstream. |

## Parité fonctionnelle (couches protocole + réseau + stores ; ≠ interface)

| Domaine | protocol / transport / core | Interface |
|---|---|---|
| Auth, inscription, jetons | ✅ | CLI seulement |
| Espaces, canaux, rôles, permissions, membres, bans | ✅ | liste espaces/canaux seulement |
| Messages (envoi, historique, édition, suppression, embeds) | ✅ | liste, envoi, historique |
| DM, groupes, appels DM (WS) | ✅ | ❌ |
| Invitations (espace, inscription), join requests | ✅ | ❌ |
| Social (amis, demandes, mutuals), présence | ✅ | ❌ |
| Recherche, jump-to-message | ✅ | saut/surbrillance seulement |
| Notifications, sons (politique) | ✅ | ❌ (pas de lecture audio) |
| Voix / LiveKit | ✅ couches client et stores | ❌ SDK jamais compilé, pas d'audio matériel |
| Fédération (registre, peering, epoch, layout LWW, explore/annuaire) | ✅ | ❌ ; stores mono-instance |
| Administration | ✅ | ❌ |
| i18n erreurs | ✅ partiel (fr/en) | ❌ |
| Accessibilité | ❌ | ❌ |

La parité P0/P1 « complète » n'est donc **pas** atteinte côté utilisateur : les couches basses
existent, l'interface et le routage multi-instances ne sont pas branchés.
