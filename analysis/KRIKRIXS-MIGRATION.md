# Migration vers le fork KriKrixs/backspace — analyse (lecture seule)

## Constat vérifié
- Le fork existe : https://github.com/KriKrixs/backspace (public, fork de TheZwiss/backspace, branche `main`, dernière activité 18/12/2026). Clone en lecture seule dans `/tmp/krikrixs/repo` (hors dépôt).
- Version du fork : **1.13.0** (tags `v1.13.0-rc.2` → `v1.13.0`), 47 commits après notre référence `c3290e3c` (v1.12.0), qui est bien son ancêtre.
- Notre instance de test `backspace-test.thelasky.fr` tourne en **1.12.0** (upstream TheZwiss, commit `068c6a1`, d'après `/api/instance/info`).
- Aucune modification du frontend upstream faite ici.

## Ampleur
| Paquet | Écart vs `c3290e3c` |
|---|---|
| `web` | 114 fichiers, +4768 / −763 |
| `shared` | 3 fichiers, +261 / −4 (`messageAlerts.ts`, types DM pins + Web Push) |
| `server` | 35 fichiers, +6478 (migration `0032`, push, DM pins, compteurs non-lus) |
| `desktop` (Electron) | 10 fichiers, +452 (badge overlay, menus contextuels natifs, l10n) — sans objet pour Tauri |

## Contenu fonctionnel (commits)
Plein écran d'un stream depuis sa tuile ; chat d'appel et liste des membres en plein écran ; fusion tuile partageur/stream ; menus clic droit (champs texte, aperçu image) ; notifications avec mentions en noms ; **Web Push serveur + client** ; **épingles DM dans la barre latérale** ; correctifs macOS plein écran ; rc acceptées côté version.

## Écarts qui touchent notre portage Tauri
1. **Fichiers modifiés des deux côtés** (conflits à prévoir) : `App.tsx`, `ImagePreview.tsx` (+ test), `Message.tsx`, `hooks/useWebSocket.ts`, `utils/imageActions.ts`. Ce sont les fichiers où nous avons remplacé `window.location.origin` (`homeInstance`) ou ajouté la barre de titre.
2. **Compatibilité serveur** : le frontend 1.13 appelle `/api/push/*` et `/api/users/@me/dm-pins` (nouveaux). Sur une instance 1.12 (la nôtre) ces routes n'existent pas : comportement non vérifié, à tester avant adoption. Le sens inverse (client 1.12 sur serveur 1.13) est a priori compatible.
3. **Web Push** : `PushController` / `webPush.ts` sont désactivés si `isElectron()` ; notre bridge rend `isElectron()` vrai, donc inactif sous Tauri (vérifié dans le code du fork). Aucune action.
4. **Bridge `window.backspace`** : le fork n'ajoute pas de méthode à `electron.d.ts` ; il utilise `showNotification` et `setBadgeCount` (déjà fournis, ce dernier en no-op). Pas de nouvelle commande Rust obligatoire ; le badge de non-lus reste à faire (déjà au reste à faire).
5. **Crates Rust** (`protocol`, `core`) : nouveaux DTO partagés (DM pins, Web Push, `messageAlerts`) ; utile seulement si ces fonctions sont portées côté natif.
6. **Liens/mises à jour** : le fork pointe release/update/source vers KriKrixs ; sans objet pour nous (updater « external »).
7. **Menus contextuels natifs et badge overlay** : implémentés dans Electron (`desktop`), pas dans `web` ; rien à porter côté frontend.

## Actions recommandées (non appliquées)
1. Décider de la **cible serveur** : si l'instance reste en 1.12, rester sur la référence actuelle ; sinon mettre l'instance en 1.13 (fork) avant d'adopter son frontend.
2. Si adoption : appliquer les 47 commits par fusion à trois voies sur `packages/web/src` en résolvant les 5 fichiers ci-dessus, puis relancer `vitest` (3405 tests) et le smoke test.
3. Tester la 1.13 contre une instance 1.12 (routes absentes) et inversement.
4. Valider la licence/attribution (AGPL-3.0, fork de TheZwiss) pour la mention dans l'application.
