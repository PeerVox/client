# État réel des critères de release

Dernière vérification : 17/12/2026, branche `feat/v1.0.0`. Rien n'a été testé contre un vrai
serveur Backspace ; tous les tests sont unitaires ou contre des serveurs simulés (wiremock).

## Décision de périmètre (audit `analysis/V1.0.0-AUDIT.md`)

**Cette livraison est une préversion technique, pas une V1.0.0 fonctionnelle.** La version du
paquet reste `0.0.1`, aucun tag `v1.0.0` ne doit être posé. Raison : aucun parcours utilisateur
complet n'a été exécuté contre un vrai serveur et l'interface ne couvre pas les fonctions P0
(voir la matrice plus bas). Cette décision est à confirmer par le responsable du projet ; la
V1.0.0 reste conditionnée aux blocages ci-dessous.

## Blocages de l'audit

| # | Blocage | État |
|---|---|---|
| 1 | Jetons gardés en mémoire (`crates/secrets/src/store.rs`), pas dans le trousseau OS | ✅ **Constaté corrigé le 25/12/2026** : un jeton écrit par un processus est relu par un autre (gnome-keyring, test `vault::persiste_entre_deux_processus`) ; non vérifié sous Windows et macOS. `SECURE_TOKEN_STORE` reste à lever côté `crates/app`. État précédent : Le répertoire `crates/secrets` est interdit d'accès à l'assistant (règle de permissions) : le correctif doit être fait par un humain ou la règle levée. Garde-fou côté application (`run::SECURE_TOKEN_STORE = false`) : `login`, `register` et `connect` (qui lisent ou écrivent le trousseau) échouent avec un message explicite ; `chat` s'ouvre sur un écran de connexion dont la session reste **en mémoire seulement** (jamais écrite sur disque ni dans le trousseau, à refaire à chaque lancement). Ce n'est qu'une mitigation, pas un correctif. À passer à `true` avec le correctif du backend. **Ne pas distribuer.** |
| 2 | Mot de passe lu avec écho | ✅ Corrigé (`crates/app/src/run.rs`). Terminal : invite sans écho (`rpassword`). `--password-stdin` redirigé : une ligne de stdin, espaces conservés. Entrée redirigée sans le drapeau : refus explicite. Secret jamais en argument ni dans les messages d'erreur. 5 tests. |
| 2b | (trouvé en corrigeant) `login`, `register`, `connect`, `logout` échouaient toujours avec « store déjà initialisé » : le trousseau était initialisé deux fois (`main.rs` puis `run.rs`) | ✅ Corrigé : initialisation unique dans `main`. Vérifié en lançant le binaire. |
| 3 | `secrets::tests::overwrite` non déterministe (état global partagé) | ⚠️ **Non corrigé, non reproduit ici** (0 échec sur 30 exécutions de `-p peervox-secrets`, 6 exécutions parallèles et 1 séquentielle du workspace). Même contrainte d'accès que le n° 1 ; l'isolation par test reste à faire. |
| 4 | Parité utilisateur P0/P1 | ✅ Périmètre réduit explicitement (préversion), matrice ci-dessous. L'implémentation de l'interface reste à faire. |
| 5 | **Gestion des fenêtres desktop (RC11+)** | ❌ **Bloquant** — aucune RC distribution avant correctif intégré et validé réellement. F1-F9 (fermer, réduire, maximiser/restaurer, déplacer, redimensionner, double-clic titre, plein écran, mémorisation taille/position, multi-écrans), conventions natives par OS, mobile sans contrôles desktop, permissions minimales, pas d'Electron. Spécification et matrice de validation : `analysis/V1-WINDOW-CONTROLS.md`. Cible : RC12. |

## Matrice P0/P1 par fonctionnalité (preuve d'un parcours UI contre un serveur réel)

Aucune ligne n'a de preuve « UI + serveur réel » : colonne ❌ partout. Les niveaux : **L1** =
protocole/transport/stores testés contre des serveurs simulés ; **UI** = écran utilisable.

| Priorité | Fonctionnalité | L1 | UI | Parcours réel |
|---|---|---|---|---|
| P0 | Connexion / inscription / jeton | ✅ | CLI | ❌ (jeton non persistant, voir n° 1) |
| P0 | Espaces et canaux : liste | ✅ | ✅ | ❌ |
| P0 | Messages : lecture, envoi, historique | ✅ | ✅ | ❌ |
| P0 | Messages : édition, suppression, réactions, réponses | ✅ | ❌ | ❌ |
| P0 | DM 1-à-1 et groupes | ✅ | ❌ | ❌ |
| P0 | Invitations d'espace, join requests | ✅ | ❌ | ❌ |
| P0 | Membres, rôles, permissions, bans | ✅ | ❌ | ❌ |
| P0 | Voix (LiveKit, appels DM) | ✅ stores | ❌ | ❌ (SDK jamais compilé) |
| P1 | Social : amis, demandes | ✅ | ❌ | ❌ |
| P1 | Présence | ✅ | ❌ | ❌ |
| P1 | Recherche, saut au message | ✅ | partiel | ❌ |
| P1 | Notifications, sons | ✅ politique | ❌ | ❌ |
| P1 | Administration | ✅ | ❌ | ❌ |
| P1 | Fédération de base (registre, peering, annuaire) | ✅ | ❌ | ❌ (stores mono-instance) |

## Critères de release

| Critère | État | Preuve / manque |
|---|---|---|
| Tests workspace | ⚠️ | Verts ici (6 exécutions parallèles, 1 séquentielle) ; l'audit a observé un échec de `secrets::tests::overwrite` (n° 3), non reproduit et non corrigé. |
| Clippy | ✅ | `cargo clippy --workspace --all-targets -- -D warnings` : 0 erreur. |
| `cargo audit` | ✅ pour les vulnérabilités | 0 vulnérabilité sur 625 dépendances. 7 avertissements : 6 « non maintenu » (`chrono`, `paste`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`) et 1 « unsound » (`lru` 0.16.4, RUSTSEC-2026-0253, correctif ≥ 0.18.2) ; tous transitifs via Iced/wgpu/zbus, aucun correctif possible de notre côté. |
| Tests d'intégration contre un serveur réel | ❌ | Aucun. |
| Binaires Linux | ✅ (x86_64) | `dist build` produit l'archive, SHA-256 valide, le binaire démarre. |
| Binaires macOS / Windows | ❌ | Configurés, jamais construits. |
| Signature des binaires | ❌ | Aucune ; nécessite des certificats (secrets C3) et un choix d'hébergement. |
| Mise à jour automatique | ❌ | Logique de comparaison de versions seulement (`bs_core::update`) ; pas de flux ni d'installation. |
| CI de release | ✅ (application Tauri) | `.github/workflows/release.yml`. Les archives dist de `peervox-app` restent locales. |
| Documentation | ✅ | `docs/INSTALL.md`, `docs/USER_GUIDE.md`, `docs/PACKAGING.md`. |
| Licence AGPL-3.0 | ✅ | `LICENSE`, SPDX, mention d'upstream. |

## Détail par couche (protocole + réseau + stores ≠ interface)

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
