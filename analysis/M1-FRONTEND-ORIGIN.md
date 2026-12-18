# M1 — Usages de `window.location` dans le frontend porté

Statut : inventaire et correctifs proposés, **aucun code modifié**. Base : `frontend/` (copie de `packages/web` v1.12.0), `grep -rnE "location\.(origin|host|hostname|href|protocol)|window\.location"` hors tests et `src/dev/`. Numéros de ligne à re-vérifier avant d'agir.

## Problème
Upstream sert la page depuis l'instance : `window.location.origin/host` y signifie « mon instance d'accueil ». Embarqué dans Tauri, la page est `tauri://localhost` (ou `http://127.0.0.1:1420` en dev) : ces valeurs deviennent fausses. `window.location` est en lecture seule, on ne peut pas le surcharger globalement.

`instanceRouting.ts` (M1) corrige déjà les **requêtes** (`fetch`, XHR, WebSocket, `src` des médias) pour les chemins `/api`, `/uploads`, `/ws`. Il ne corrige pas les **valeurs lues** pour l'identité ou la construction d'URL.

## Correctif commun proposé (un seul point)
Créer `src/platform/homeInstance.ts` :
- `homeOrigin()` : origine d'instance configurée (celle de `instance_url_get`, mémorisée par `bootInstance()`), sinon `window.location.origin` (web/Electron : comportement inchangé) ;
- `homeHost()` = `new URL(homeOrigin()).host`, `homeHostname()` = `.hostname`.

Puis remplacement mécanique des lignes de la catégorie A/B ci-dessous. Remplacement de ~25 occurrences ; les composants ne changent pas de logique. À valider par tests unitaires (`homeInstance.test.ts`) et par la suite existante (les tests upstream supposent `window.location` = jsdom : `homeOrigin()` doit retomber dessus hors Tauri).

## Catégories
- **A — identité d'instance** (comparaison / domaine d'accueil) : à remplacer par `homeOrigin/Host/Hostname`.
- **B — base de résolution d'URL relative** (`new URL(x, window.location.origin)`) : idem A.
- **C — navigation de la page** (`reload`, `pathname`, `search`, `href='/login'`) : **conserver** (concerne la page Tauri, pas l'instance).
- **D — affichage seul** : remplacer par `homeHost()` (cosmétique).
- **E — cas particulier** : voir note.

## Inventaire

| # | Fichier:ligne | Usage | Cat. | Correctif proposé |
|---|---|---|---|---|
| 1 | `components/JoinPage.tsx:241` | hôte d'origine de l'invitation (repli `location.host`) | A | `homeHost()` |
| 2 | `components/JoinPage.tsx:253` | `window.location.href = targetUrl` (redirige vers l'instance cible) | E | En Tauri, quitterait l'application. Remplacer par l'ouverture externe (`opener`, hors `core:default`) ou, si l'instance cible est l'instance configurée, par navigation interne `/join/...`. Décision produit requise. |
| 3 | `components/chat/imageMenuItems.tsx:57` | `new URL(source, origin)` pour télécharger une image | B | `homeOrigin()` |
| 4 | `components/chat/imageMenuItems.tsx:65` | idem, sticker | B | `homeOrigin()` |
| 5 | `components/chat/imageMenuItems.tsx:67` | `url.origin === location.origin` (upload local ?) | A | `homeOrigin()` |
| 6 | `components/modals/ConnectAndJoinModal.tsx:104` | `user.homeInstance \|\| location.host` | A | `homeHost()` |
| 7 | `components/modals/settingsPanels/AccountPanel.tsx:123` | `attachProof(location.hostname)` : preuve de rattachement du compte | A | `homeHostname()` ; **critique** : une mauvaise valeur casse le rattachement de compte |
| 8 | `components/projectHub/InstanceSection.tsx:28` | affichage de l'hôte | D | `homeHost()` |
| 9 | `utils/identity.ts:99` | sentinelle origine vide → `location.host` | A | `homeHost()` |
| 10 | `utils/identity.ts:226` | `domain !== location.host` (utilisateur distant ?) | A | `homeHost()` |
| 11 | `components/chat/FriendsPage.tsx:530` | `${nom}@${location.host}` (ajout d'ami) | A | `homeHost()` |
| 12 | `components/chat/OuterSpaceSection.tsx:72` | exclusion de l'instance d'accueil du flux directory | A | `homeOrigin()` |
| 13 | `components/chat/embeds/VideoEmbed.tsx:42` | paramètre `origin=` envoyé à l'iframe vidéo | E | **Conserver** : c'est l'origine de la page qui embarque l'iframe (YouTube vérifie la page). Non lié à l'instance. À tester en WebView. |
| 14 | `components/modals/InviteModal.tsx:57` | origine de l'invitation (repli) | A | `homeOrigin()` ; **critique** : liens d'invitation générés |
| 15 | `components/projectHub/CommunityCard.tsx:315` | statut de communauté vs instance d'accueil | A | `homeOrigin()` |
| 16 | `components/projectHub/CommunityCard.tsx:364` | `canonicalOrigin(location.origin)` | A | `homeOrigin()` |
| 17 | `utils/tusUrl.ts:15` | base des envois tus (repli) | B | `homeOrigin()` ; **critique** : téléversements (XHR déjà réécrit, mais l'URL `Location` renvoyée est absolue) |
| 18 | `utils/tusUrl.ts:26` | endpoint `/api/files/` | B | `homeOrigin()` |
| 19 | `utils/imageActions.ts:6` | `new URL(url, origin)` | B | `homeOrigin()` |
| 20 | `components/chat/Message.tsx:350` | chemin d'un média relatif | B | `homeOrigin()` (seul `.pathname` est utilisé : impact nul, cohérence) |
| 21 | `components/chat/Message.tsx:356` | idem pièce jointe | B | idem |
| 22 | `components/modals/settingsPanels/DesktopPanel.tsx:254` | affiche l'instance connectée | D | `homeOrigin()` (affiche enfin la vraie instance) |
| 23 | `components/modals/ConnectedInstances.tsx:1260` | affichage de l'hôte | D | `homeHost()` |
| 24 | `utils/inviteParser.ts:31` | un lien d'invitation pointe-t-il sur nous ? | A | `homeOrigin()` ; **critique** |
| 25 | `utils/inviteParser.ts:52` | idem (origine explicite) | A | `homeOrigin()` ; **critique** |
| 26 | `utils/inviteParser.ts:119` | base de génération de lien | A | `homeOrigin()` ; **critique** |
| 27 | `stores/instanceStore.ts:194` | `normalizeOrigin(o) === location.origin` (est-ce l'instance d'accueil ?) | A | `homeOrigin()` ; **critique** (registre multi-instance) |
| 28 | `stores/instanceStore.ts:218` | `location.hostname === homeDomain` | A | `homeHostname()` |
| 29 | `stores/instanceStore.ts:724` | `homeInstance ?? location.host` | A | `homeHost()` |
| 30 | `stores/instanceStore.ts:1091` | `homeOrigin = location.origin` | A | `homeOrigin()` ; **critique** |
| 31 | `stores/instanceStore.ts:1260` | saute l'instance d'accueil | A | `homeOrigin()` |
| 32 | `stores/instanceStore.ts:1671` | origine d'accueil passée à un résolveur | A | `homeOrigin()` |
| 33 | `stores/spaceStore.ts:73` | `origin === location.origin` → `''` (sentinelle accueil) | A | `homeOrigin()` ; **critique** : détermine quel client API sert un espace |
| 34 | `hooks/useWebSocket.ts:129-130` | URL du WebSocket principal | A | Déjà couvert par `instanceRouting.ts` (le constructeur `WebSocket` est enveloppé, l'hôte de la page est réécrit). Remplacer quand même par `homeOrigin()` pour ne plus dépendre de la réécriture. |
| 35 | `platform/instanceRouting.ts:13` | `pageOrigin` par défaut | C | Conserver : c'est précisément l'origine de la page. |

Conservés (catégorie C, concernent la page Tauri) : `main.tsx:75`, `InstancePicker.tsx:21`, `lazySettingsPanels.tsx:97`, `SwUpdatePrompt.tsx:132` (`reload`) ; `api/client.ts:998-1001` et `DeleteAccountModal.tsx:93` (`/login`) ; `dmOriginFailover.ts:39-44` (`pathname`, `search`) ; `i18n/index.ts:71` (`search`). Commentaires seuls : `SpaceInviteCard.tsx:82`, `crossStoreResolvers.ts:57`, `identity.ts:95`, `CommunityCard.tsx:33`, `instanceStore.ts:723`, `spaceStore.ts:66`. Lecture de `location.origin` sur un objet `location` local (non `window`) : `ChannelNotificationPopover.tsx:75`, `useNotificationSettings.ts:59`, `MobileSpacesScreen.tsx:463` : hors sujet.

Total : 35 lignes à traiter (31 A/B/D, 2 E, 2 déjà couvertes ou conservées), contre « ~20 » annoncé à l'audit M0.

## Points à trancher
1. **#2** (`JoinPage`, navigation vers une autre instance) : ouverture externe ou navigation interne ?
2. **Multi-instance** : `homeOrigin()` suppose une instance d'accueil unique par installation. Le changement d'instance passe aujourd'hui par `instance_url_set` + rechargement.
3. **#13** : confirmer en WebView réelle que l'iframe vidéo accepte `origin=tauri://localhost`.

## Ordre d'application suggéré
1. `homeInstance.ts` + test. 2. Entrées critiques (#7, 14, 17, 18, 24-27, 30, 33). 3. Le reste. 4. Vérifier `vitest` complet à chaque étape (les tests upstream reposent sur jsdom).
