# M1 — Correctifs d'origine appliqués

Suite de `M1-FRONTEND-ORIGIN.md` (audit). Fichiers sous `frontend/` ; licence AGPL-3.0 upstream inchangée.

## Mise en œuvre
- `src/platform/homeInstance.ts` : `homeOrigin()`, `homeHost()`, `homeHostname()`, `setHomeInstance()`. Instance configurée si connue, sinon `window.location` (web/Electron : comportement upstream identique).
- `bootInstance()` (`tauriBridge.ts`) appelle `setHomeInstance()` avant le premier rendu, en plus de `installInstanceRouting()`.
- Remplacement mécanique de `window.location.origin|host|hostname` dans 18 fichiers (hors commentaires) : `JoinPage`, `imageMenuItems`, `ConnectAndJoinModal`, `AccountPanel`, `InstanceSection`, `identity`, `FriendsPage`, `OuterSpaceSection`, `InviteModal`, `CommunityCard`, `tusUrl`, `imageActions`, `Message`, `DesktopPanel`, `ConnectedInstances`, `inviteParser`, `instanceStore`, `spaceStore`. Dans `instanceStore.ts` et `CommunityCard.tsx`, l'import est aliasé (`homeOrigin as getHomeOrigin`) car une variable locale `homeOrigin` existe déjà.
- `useWebSocket.ts` : l'URL du WebSocket d'accueil dérive de `homeOrigin()` (plus de dépendance à la seule réécriture de `instanceRouting`).
- Nombre d'occurrences remplacées : 31 lignes sur 35 listées ; les 4 autres : `VideoEmbed` (conservé), `instanceRouting` (conservé), `JoinPage:253` (voir ci-dessous), `useWebSocket` (traité à part).

## Décisions sur les 3 points ouverts
1. **`JoinPage:253` (redirection vers une autre instance).** En Tauri : `window.open(url, '_blank', 'noopener,noreferrer')` au lieu de `location.href`. Raison : naviguer la WebView remplacerait l'application et exposerait le pont IPC à une autre instance. Hors Tauri : inchangé. *Non vérifié* : le comportement réel de `window.open` en WebView Tauri (sans plugin `opener`, il peut ne rien faire). À valider en WebView ; à défaut, ajouter `opener` avec une capability dédiée.
2. **Instance d'accueil unique.** Retenue (simple, conforme au portage) : une installation = une instance d'accueil, changée via `instance_url_set` + rechargement. Les autres instances passent par le registre multi-instance upstream, qui utilise des origines absolues.
3. **`VideoEmbed` `origin=`.** Conservé tel quel : c'est l'origine de la page qui embarque l'iframe, pas l'instance. À tester en WebView réelle (YouTube peut refuser `tauri://localhost`).

## `http://` (sélecteur d'instance)
V1 = https-only (voir `M1-FRONTEND-CSP.md`). Le sélecteur **accepte** `http://` (LAN de test) mais affiche un avertissement non bloquant (chiffrement absent, CSP possible blocage). Aucune modification de la CSP ni du Rust. La commande `instance_url_set` accepte déjà `http://` ; la CSP du build empaqueté bloquera néanmoins les requêtes `http:` : l'avertissement le dit. L'usage LAN fonctionne en `pnpm dev` (proxy Vite).

## Tests
`homeInstance.test.ts` (3), `homeInstanceUsage.test.ts` (3 : tus, invitations, repli), `InstancePicker.test.tsx` (+2 : avertissement http, absence en https). Suite complète : voir le rapport.

## Limites
- Aucun test en WebView réelle.
- Les tests upstream ne couvrent pas tous les consommateurs modifiés (ex. `instanceStore`) avec une instance configurée ; ils passent car, sans instance, le repli est identique.
- `AccountPanel` (preuve de rattachement) : correctif appliqué mais non exercé avec une instance configurée.
