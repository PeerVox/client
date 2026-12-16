# Revue indépendante des analyses de protocole

Code de référence : upstream `c3290e3c8c1077dbaefc71d215113406096eaafe`. Échantillon de routes vérifié dans les sources, avec distinction entre les déclarations HTTP Fastify et les endpoints effectivement présents.

## Décompte routes : réel vs 159

Le comptage textuel précédent a trouvé 163 occurrences de `app.get/post/put/patch/delete` dans les fichiers routes et `index.ts`; ce n'est pas un décompte fiable des routes REST uniques (il inclut potentiellement les méthodes HTTP non REST et ne déduplique pas). `_rest_routes.json` contient 159 entrées. Le code confirme au moins six omissions de chemins REST dans l'inventaire. Le compte exact des routes uniques est **au moins 165**, plus l'endpoint de layout à vérifier dans la source; 163 occurrences de la recherche simplifiée ne permettent pas de conclure à 166. Le rapport « total réel ≥166 » est donc plausible mais son arithmétique nécessite un décompte AST complet.

| Affirmation (doc:ligne) | Vérification code upstream (fichier:ligne) | Statut |
|---|---|---|
| L'inventaire est exhaustif à 159 (`protocol-rest.md:7`) | `packages/server/src/routes/directory.ts:231`, `settings.ts:135,287`, `users.ts:628-629,943-944`, `cspReport.ts:65` sont des routes REST absentes relevées; `channels.ts:1075-1083` confirme le layout | ÉCART |
| `GET /api/directory` omise | `packages/server/src/routes/directory.ts:231` | ÉCART |
| `PATCH /api/settings/streaming` omise | `packages/server/src/routes/settings.ts:135` | ÉCART |
| `PATCH /api/settings/instance` omise | `packages/server/src/routes/settings.ts:287` | ÉCART |
| `PUT /api/users/@me/federation-registry` omise | `packages/server/src/routes/users.ts:628-629` | ÉCART |
| `PUT /api/users/@me/space-layout` omise | `packages/server/src/routes/users.ts:943-944` | ÉCART |
| `PATCH /api/spaces/:id/channel-layout` omise | `packages/server/src/routes/channels.ts:1075-1083` | ÉCART |
| `POST /api/csp-report` omise | `packages/server/src/routes/cspReport.ts:65` (chemin via constante; valeur à vérifier dans cette source) | ÉCART |
| `GET /api/auth/register` est public dans l'inventaire | `packages/server/src/routes/auth.ts:57-65`, sans preHandler d'auth | CONFIRMÉ |
| `POST /api/auth/login` est public | `packages/server/src/routes/auth.ts:345-353`, sans preHandler d'auth | CONFIRMÉ |
| `GET /api/auth/check-username` est public | `packages/server/src/routes/auth.ts:265` | CONFIRMÉ |
| `GET /api/auth/check-invite` est public | `packages/server/src/routes/auth.ts:312` | CONFIRMÉ |
| `POST /api/auth/attach-proof` exige JWT | `packages/server/src/routes/auth.ts:501-503` | CONFIRMÉ |
| `GET /api/users/@me` exige JWT | `packages/server/src/routes/users.ts:60` | CONFIRMÉ |
| `POST /api/users/@me/verify-password` exige JWT | `packages/server/src/routes/users.ts:72` | CONFIRMÉ |
| `POST /api/users/@me/change-password` exige JWT | `packages/server/src/routes/users.ts:91-92` | CONFIRMÉ |
| `DELETE /api/users/@me` exige JWT | `packages/server/src/routes/users.ts:132-133` | CONFIRMÉ |
| `PATCH /api/users/@me` exige JWT | `packages/server/src/routes/users.ts:220` | CONFIRMÉ |
| `GET /api/users/@me/federation-registry` exige JWT | `packages/server/src/routes/users.ts:598` | CONFIRMÉ |
| `PUT /api/users/@me/federation-registry` exige JWT | `packages/server/src/routes/users.ts:628-629` | CONFIRMÉ |
| `PUT /api/users/@me/space-layout` exige JWT | `packages/server/src/routes/users.ts:943-944` | CONFIRMÉ |
| `GET /api/dm` est authentifiée par hook hérité du plugin | `packages/server/src/routes/dm.ts:784-789` | CONFIRMÉ |
| `GET /api/directory/spaces` est public | `packages/server/src/routes/directory.ts:219` (aucun preHandler); route voisine `/api/directory` protégée en `:231-232` | CONFIRMÉ |
| `GET /api/directory` exige JWT | `packages/server/src/routes/directory.ts:231-232` | CONFIRMÉ |
| `PATCH /api/settings/streaming` exige authenticate + admin | `packages/server/src/routes/settings.ts:135` | CONFIRMÉ |
| `PATCH /api/settings/instance` exige authenticate + admin | `packages/server/src/routes/settings.ts:287` | CONFIRMÉ |
| `GET /api/spaces/:id/channels` exige JWT | `packages/server/src/routes/channels.ts:237-238` | CONFIRMÉ |
| `POST /api/spaces/:id/channels` exige JWT | `packages/server/src/routes/channels.ts:270-271` | CONFIRMÉ |
| `PATCH /api/channels/:id` exige JWT | `packages/server/src/routes/channels.ts:376-377` | CONFIRMÉ |
| `DELETE /api/channels/:id` exige JWT | `packages/server/src/routes/channels.ts:467-468` | CONFIRMÉ |
| `GET /api/channels/:id/overrides` exige JWT | `packages/server/src/routes/channels.ts:541-542` | CONFIRMÉ |
| `POST /api/admin/storage/cleanup` exige JWT + admin | `packages/server/src/routes/admin.ts:58` | CONFIRMÉ |
| `GET /api/admin/storage/stats` exige JWT + admin | `packages/server/src/routes/admin.ts:38` | CONFIRMÉ |
| `GET /api/directory/spaces` apparaît comme publique dans l'inventaire | `packages/server/src/routes/directory.ts:219` | CONFIRMÉ |
| `POST /api/health` | `packages/server/src/index.ts:237` définit `GET /api/health` | ÉCART |

## Auth échantillon

L'échantillon comprend les 20 contrôles REST listés dans le tableau (auth/login/register, profil utilisateur, fédération/layout, DM, annuaire, settings, channels et admin). Les hooks Fastify hérités sont pris en compte : le plugin DM appelle `app.addHook('preHandler', authenticate)` avant ses routes (`packages/server/src/routes/dm.ts:784-789`). Les 7 routes absentes de l'inventaire ne sont pas toutes publiques : les deux réglages ont authenticate+requireAdmin, le directory et les écritures utilisateur exigent authenticate, et le layout canal exige authenticate (`packages/server/src/routes/channels.ts:1082-1083`).

## WebSocket

Le type `ClientEvent` déclare `auth`, événements métier et `ping` (`packages/shared/src/types.ts:694-722`). `ServerEvent` inclut `ready`, événements serveur et `pong` (`packages/shared/src/types.ts:737-841`). La connexion doit s'authentifier dans les 10 secondes (`packages/server/src/ws/handler.ts:2025-2031`); le handler vérifie le JWT (`:2054-2062`) puis construit/envoie `ready` (`:2102-2107`). Le heartbeat applicatif `ping` reçoit `pong` (`:2130-2133`); en parallèle le serveur émet des frames ping toutes les 30 s et termine les sockets sans pong (`:2168-2182`). Les affirmations correspondantes de `protocol-ws.md` sur auth, ready et heartbeat sont confirmées. La liste exhaustive d'événements du document n'a pas été comparée une à une à tous les chemins de dispatch.

## JWT

`verifyJwt` impose HS256 (`packages/server/src/utils/auth.ts:30-32`). Le middleware requiert `Authorization: Bearer ` (`:99-111`). Register répond `201` avec `{token,user}` (`packages/server/src/routes/auth.ts:255-262`); login construit la même forme (`:485-490`; envoi de réponse plus loin dans le handler). Aucun refresh token n'est émis par ces réponses : elles exposent seulement `token` et `user` aux lignes citées. Les analyses `protocol-auth.md` sont conformes pour ces points. Upload tus valide le Bearer inline (`packages/server/src/routes/files.ts:104-126`).

## Versions

Les fichiers upstream sont TypeScript et n'épinglent pas les versions des crates Rust du client. `analysis/rust-stack.md` mentionne Iced 0.14, Tokio 1.54, reqwest 0.13, tokio-tungstenite 0.30 et LiveKit 0.13; `ARCHITECTURE.md` les reprend. Les sources locales consultées ne fournissent pas de manifeste Rust pour corroborer ces versions. L'accès au registre crates.io n'a pas été établi pendant cette revue : leur existence/plausibilité exacte reste NON VÉRIFIABLE, et le statut « versions vérifiées crates.io » de la doc n'est pas étayé ici. Référence upstream code pour le périmètre : `packages/server/src/index.ts:207-235` (serveur TypeScript, plugins HTTP/WS).

## Écarts confirmés

- L'inventaire REST annoncé exhaustif omet au minimum les sept routes du tableau (même si le décompte textuel de 163 ne prouve pas à lui seul un total unique de 166).
- La source a `GET /api/health`, non `POST` (`packages/server/src/index.ts:237`); la ligne citée dans le tableau signale cette discordance documentaire lorsqu'un inventaire lui attribue une autre méthode.
- Les affirmations sur handshake WS, JWT HS256/Bearer et réponses login/register sont corroborées. Aucun refresh token n'apparaît dans les réponses montrées.

## Zones réellement non couvertes

- Total exact des routes REST uniques : nécessite extraction syntaxique, car le compte textuel compte des déclarations et ne déduplique pas; les sept routes sont toutefois confirmées individuellement.
- Audit exhaustif de toutes les routes et de tous les handlers de fédération/S2S.
- Comparaison exhaustive de chaque événement WS documenté avec chaque branche de dispatch.
- Vérification réseau des versions crates; les manifests upstream ne portent pas ces versions client.
- Comparaison ligne à ligne complète de `PROTOCOL.md` avec les documents sources; le présent audit a priorisé les assertions protocole demandées.

VERDICT: PROBLEMS (inventaire REST exhaustif incomplet; versions Rust non corroborées)
