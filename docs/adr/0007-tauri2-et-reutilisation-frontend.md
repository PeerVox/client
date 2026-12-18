# ADR-0007 — Tauri 2 et réutilisation du frontend upstream

## Statut
Accepté pour la migration M0, avec portage progressif et validations par plateforme.

## Date
18/12/2026

## Contexte
La direction précédente prévoyait une interface Rust native Iced. La directive M0 fixe désormais le portage du client Electron existant : l'interface web React upstream reste la source de l'UI, Tauri 2 remplace Electron et les services natifs migrent progressivement vers Rust. Les endpoints et événements Backspace ne changent pas.

Le workspace dispose déjà de `protocol`, `transport`, `core`, `secrets` et `media`. L'interface Iced existe également, mais son parcours d'exécution n'est pas le frontend cible. Le shell doit garder les privilèges natifs dans le processus Rust, exposer des commandes IPC étroites et conserver l'isolation du contenu web. La licence amont constatée pour `packages/web` et `packages/desktop` est AGPL-3.0-only ; le projet porte la même expression de licence.

## Decision
- Tauri 2 est le shell desktop et mobile cible ; Electron est retiré après migration fonctionnelle, pas au début du portage.
- Le frontend React/Vite upstream est réutilisé conformément à sa licence et reste source de vérité visuelle/comportementale pendant les étapes de migration.
- Les crates `protocol`, `transport`, `core`, `secrets` et `media` sont les services Rust réutilisables. Le shell Tauri ne duplique pas leur logique.
- Les commandes Tauri sont un adaptateur IPC versionné et minimal au-dessus de ces crates. Les secrets, jetons et règles d'autorisation restent dans le processus Rust ; aucune commande générique d'exécution ou d'accès filesystem n'est exposée.
- Le serveur Backspace reste inchangé. Le client continue d'utiliser son REST, WebSocket, JWT Bearer et LiveKit existants.
- `crates/ui` (Iced) et `crates/app` (CLI/Iced) sont conservés pendant la migration pour éviter une régression et permettre le portage incrémental. Ils ne constituent pas le renderer Tauri final.
- Aucune capability/plugin Tauri n'est activée sans besoin et examen de sa portée. Les permissions nécessaires sont ajoutées par capability dédiée.
- La version Rust du shell est évaluée séparément du MSRV historique du workspace. Le MSRV devra être relevé de manière coordonnée si les plugins officiellement retenus l'exigent.

## Alternatives considérées

### Continuer Iced comme UI principale
Rejeté pour cette direction : cela oblige à reconstruire l'interface et les comportements existants. Iced peut rester une UI de transition, mais n'est plus l'objectif produit.

### Réécrire le protocole côté serveur
Rejeté : la compatibilité avec les serveurs upstream sans modification du protocole est une contrainte explicite.

### Réimplémenter immédiatement toutes les fonctions Electron
Rejeté : risque et coût élevés. Les services natifs sont migrés par tranches, en priorisant auth/secrets, persistance d'instance, deep links, notifications, puis fonctions dépendantes des plateformes comme capture média et raccourcis globaux.

## Conséquences
- (+) Réutilisation de l'interface, styles, routes et conventions upstream au lieu d'une UI parallèle.
- (+) Conservation du protocole et réemploi du code Rust déjà testé.
- (+) Surface IPC contrôlée et accès aux secrets séparé du JavaScript.
- (−) Compatibilité et rendu varient selon WebView2, WKWebView, WebKitGTK et Android System WebView ; tests visuels et fonctionnels requis sur les versions supportées.
- (−) Certaines fonctions desktop ne s'appliquent pas au mobile ; les plugins et permissions Android/iOS ont leurs propres implémentations natives.
- (−) Une dépendance Tauri/plugin peut relever le MSRV et les dépendances système Linux ; décision à valider avant ajout au workspace principal.
- (−) La compilation iOS nécessite macOS/Xcode ; l'intégration Gitea devra avoir des runners adaptés et des secrets de signature non versionnés.
