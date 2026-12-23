# Questions à valider avant v1.0.0-rc.34

Contexte : portage du fork amont KriKrixs vers backspace-clientrs (client Rust natif, shell Tauri, frontend React). Ce fichier consigne les doutes et choix assumés à faire valider par l'utilisateur avant le tag `v1.0.0-rc.34`. Les décisions restent humaines ; rien ci-dessous n'a été validé en réel sauf mention contraire.

## 1. F6 — orientation EXIF (« upright ») de l'aperçu d'image

- **Fait / assumé** : le portage de l'aperçu d'image (`ImagePreview`) reprend la fermeture par Escape (garde `defaultPrevented`, tests ajoutés). La correction d'orientation EXIF (« upright »), du même commit amont `8f65128c`, n'a pas été portée : son côté client n'est pas identifié.
- **Résolu (investigation)** : le correctif « upright » et la suppression des métadonnées JPEG sont **entièrement côté serveur** (`packages/server/src/utils/jpegMetadata.ts`, `thumbnail.ts`, `files.ts`, `embedResolver.ts`, via sharp). Le seul volet **client** de `8f65128c` est la fermeture par Escape, déjà portée (F6). **Rien à porter côté client** ; l'orientation dépend d'une mise à jour du serveur.
- **Question** : faut-il porter la correction d'orientation (et la suppression des métadonnées JPEG à l'envoi) ?
- **Impact si « non »** : les photos prises en portrait avec un téléphone peuvent apparaître de travers dans l'aperçu.

## 2. F9 — divergences assumées par rapport à l'amont (badges non lus)

- **Fait / assumé** :
  - notre `SpaceUnreadBadge` lit `mentions[origin]`, là où l'amont lit `counts` ;
  - nous gardons `FriendRequestBadge` pour les DM, là où l'amont a `DmUnreadBadge` ;
  - `origin` est optionnel côté `SidebarItem`.
- **Question** : ces divergences sont-elles acceptables, ou faut-il s'aligner sur l'amont ?
- **Impact si « non »** : alignement à refaire (badges, store des non-lus, tests), avec risque de régression sur les comptes de mentions et les demandes d'ami, et surcoût à chaque futur portage.

## 3. F10 — bornage `right-20` de la rangée de spectateurs (StreamTile)

- **Fait / assumé** : la rangée des spectateurs (watchers) de `StreamTile` est bornée par `right-20`. C'est une déviation assumée par rapport à l'amont.
- **Question** : ce bornage est-il acceptable, ou faut-il l'ajuster (valeur ou comportement) ?
- **Impact si « non »** : chevauchement possible avec d'autres éléments de la tuile, ou rangée tronquée selon la largeur ; ajustement CSS à reprendre et à valider visuellement.

## 4. Permission `toggle_devtools` en release

- **Fait / assumé** : la permission `toggle_devtools` est accordée dans les builds de release. La commande est inerte hors debug/RC (elle répond une erreur hors feature `devtools`).
- **Question** : faut-il retirer cette permission des builds de release, ou la garder ?
- **Impact si « non » (retrait)** : Ctrl+Shift+I cesse de fonctionner dans les RC, donc plus de console pour diagnostiquer le vocal ; il faudrait une permission propre aux builds RC. Si on la garde : surface d'ACL légèrement élargie, sans effet fonctionnel en release.

## 5. Traductions de/pt/ru/zh des clés F9

- **Fait / assumé** : les clés `voiceActive`, `voiceHeading_*`, `voiceMore_*` et `voiceLoading` sont reprises de l'amont pour de, pt, ru et zh, sans relecture par un natif.
- **Question** : faut-il une relecture native ?
- **Impact si « non »** : libellés potentiellement approximatifs ou incorrects dans ces quatre langues (sans conséquence fonctionnelle).

## 6. Boucle vocale RC29

- **Fait / assumé** : le correctif vocal de la RC29 (`bundlePolicy: 'max-bundle'` sous Linux) n'est pas démontré en réel : pas de build Rust local, pas de runner macOS. Seuls les tests unitaires (jsdom, WebRTC simulé) l'ont couvert.
- **Question** : faut-il un test manuel sur un appareil (entrée en salon vocal, audio dans les deux sens, partage d'écran) ?
- **Impact si « non »** : le vocal peut rester cassé en réel sans que personne ne le sache avant les utilisateurs ; la cause racine reste non prouvée.

## 7. Serveur officiel 1.12.0 — routes spectateurs et overrides

- **Fait / assumé** : le serveur officiel 1.12.0 ne fournit ni `/api/channels/:id/viewers` ni `POST /api/channels/:id/overrides/sync`. Le portage client est tolérant, mais sans ces routes les fonctionnalités F10 (spectateurs) et la synchronisation des overrides ne peuvent pas fonctionner.
- **Résolu (investigation)** : ces routes n'existent que dans le `dev` amont **non publié** — ajoutées par `350683982` (viewers) et `203c54aa7` (sync overrides), datés du 21/12/2026, **postérieurs au tag `v1.14.0`** (coupe du 20/12/2026, `3db497749`). Donc **aucune version publiée de serveur ne les fournit** ; le `dev` non publié est la seule source. Le client est tolérant (dégrade silencieusement), donc ces fonctions restent inertes contre tout serveur publié actuel.
- **Question** : ces fonctionnalités dépendent-elles d'un serveur plus récent ? Quelle version minimale doit-on annoncer ?
- **Impact si « non » (pas de version minimale)** : les utilisateurs d'un serveur 1.12.0 verront des fonctions inertes ou en erreur, sans explication ; il faudrait masquer ou dégrader ces fonctions selon la version du serveur.

## 8. macOS — menu « Fenêtre »

- **Fait / assumé** : `NSApp.windowsMenu` n'est pas contrôlable depuis wry ; le menu « Fenêtre » de macOS n'est donc pas pilotable.
- **Question** : est-ce acceptable ?
- **Impact si « non »** : il faudrait un correctif natif (appel Objective-C direct) ou un changement de couche fenêtrage, avec un coût de maintenance supplémentaire.

## 9. macOS — cycle de vie de la fenêtre

- **Fait / assumé** : la fenêtre est masquée à la fermeture, quitte le plein écran, et réapparaît sur Reopen. Ce comportement n'a pas été validé sur appareil.
- **Question** : faut-il un test macOS avant la RC34 ?
- **Impact si « non »** : risque de fenêtre introuvable après fermeture, de plein écran bloqué ou d'une application impossible à quitter proprement, découvert par les utilisateurs.
