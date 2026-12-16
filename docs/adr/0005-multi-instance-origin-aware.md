# ADR-0005 — Multi-instance « origin-aware »

## Statut
Proposé (conception ; implémentation M3+, seul le prototypage des types est dans M0).

## Contexte
Le client web gère plusieurs instances (`docs/systems/client-federation.md`, ADR upstream 0002) : origine `''` = home, URL complète = remote ; objets étiquetés par origine ; un WS par instance ; le mot de passe n'est vérifié que par le home, un secret par remote est obtenu via `POST /api/users/@me/federation-credential` ; registre d'instances (états connected/disconnected/unreachable/auth_expired) synchronisé par `PUT /api/users/@me/federation-registry` (LWW) ; topologie via `PATCH /api/users/@me {replicatedInstances}` ; `peer/ensure` à chaque session distante ; `userKey = <hôte sans port>:<userId>` ; DM identifiés par `federatedId` avec copie épinglée par origine. L'epoch guard et les HMAC S2S sont côté serveur (le client ne signe pas).

## Decision
- Type `Origin` (newtype `String`, dans `core`) : `""` = home, sinon URL normalisée (schéma + hôte + port éventuel, sans slash final).
- **Toute entité porte son `Origin`** ; clés composites `(Origin, id)` ; les ids (snowflake, chaînes décimales) sont comparés numériquement (u64).
- `InstanceStore` : une entrée par origine (état de connexion, `ConnState`, token référencé dans le keyring par origine). `FederationStore` : registre, topologie, DM fédérés.
- Routage : chaque requête/commande est routée vers l'instance de l'origine de l'objet concerné ; jamais de requête inter-origine implicite.
- Fan-out (explore/directory) : requêtes parallèles par instance, résultats fusionnés et étiquetés ; l'échec d'une instance n'échoue pas l'ensemble (résultat partiel signalé).
- Layout des espaces : LWW sur `layoutUpdatedAt` ; ne pas écrire tant que la synchro initiale n'est pas terminée (gate « sync-ready »).
- DM fédérés : afficher uniquement les messages de la copie épinglée.
- Le client n'implémente ni epoch guard ni signature S2S.
- **M0** : une seule instance (home), mais les signatures de `transport` prennent une base URL, et `app` stocke le token par `origin` pour ne pas casser le modèle ensuite.

## Alternatives écartées
- **Client mono-instance puis refonte** : tags d'origine difficiles à rétro-ajouter partout.
- **Un processus par instance** : coût mémoire, pas de vue unifiée.
- **Proxy côté serveur seulement** : ne couvre pas les remotes indépendants.

## Conséquences
- (+) Modèle de données compatible fédération dès le départ.
- (−) Complexité (états, LWW, DM) : risque principal de M3 ; tests de scénarios multi-instances nécessaires.
- Risques : origines avec ports (identité sans port), instances injoignables, `auth_expired` par instance, divergence LWW.
