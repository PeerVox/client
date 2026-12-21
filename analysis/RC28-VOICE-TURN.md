# RC28 — Rejet TURN WebKit persistant malgré le sanitiseur (analyse frontend)

Date : 21/12/2026. Périmètre : `frontend/` uniquement. Aucun log réel de l'utilisateur n'était disponible sur cette machine (Debian, pas d'app lancée, pas de `diagnostics.log`) ; le source WebKit n'est pas présent non plus. **La cause exacte n'est donc PAS établie.** Ce document classe les hypothèses par preuve.

## (a) Ordre d'installation — hors de cause (prouvé par lecture)
- `adapterFactory({...})` est appelé au top-level de `livekit-client.esm.mjs:3020` ; la branche `safari` (UA `AppleWebKit/`, `:184-186`) appelle `shimRTCIceServerUrls` (`:2992`, définie `:1602`) à l'évaluation du module.
- `main.tsx` importe `App` → … → `livekit-client` (évalué en premier), puis `installRtcDiagnostics()` s'exécute : chaîne finale = wrapper RC26 → shim adapter → natif. Aucune `Room` n'existe encore.
- Le shim adapter ne modifie que `url`→`urls` (pas de réécriture de query) : il ne peut ni causer ni masquer le rejet.

## (b) Interception du `new RTCPeerConnection` du moteur — hors de cause (prouvé par lecture)
- `RTCEngine`/`PCTransport.createPC` (`:20488`) utilise l'identifiant global nu `RTCPeerConnection` : résolu à l'appel sur `window`, donc le wrapper est bien appelé. Aucune référence capturée (`:15284` ne fait qu'un `typeof`).
- Le frontend ne fournit pas `rtcConfig.iceServers` (`useLiveKit.ts:912`) ; `makeRTCConfiguration` (`:23718-23730`) copie les `urls` du serveur tels quels : le wrapper voit la config réelle. Un second chemin existe (`:38122`, connection check avec `iceTransportPolicy: 'relay'`), qui passe par le même constructeur.
- Limite : le wrapper ne reproduit pas `generateCertificate` statique (non utilisé par livekit ici).

## (c) Couverture de `sanitizeTurnUrl` — la seule zone de doute réelle
Sondage exécuté (vitest) avant correctif :
| Entrée | Sortie RC26 | Commentaire |
|---|---|---|
| `turn:h:3478?` | inchangée | query vide non retirée (`url.search` = '') |
| `turn:h:3478?transport=udp#f` | inchangée | fragment conservé |
| `turn:h:3478??transport=udp`, `?a?transport=udp`, `…udp?`, `…udp&` | corrigées | |
| `turns:h:443?transport=tcp` | inchangée (conforme) | |

**Point central** : si le serveur LiveKit émet des URL déjà conformes (`turn(s):host:port?transport=udp|tcp`, forme standard LiveKit), le sanitiseur est un **no-op** et WebKit rejette quand même. Dans ce cas la prémisse de RC25 (« second `?` ») est fausse ou incomplète. Le texte « `RTCPeerConnection.cpp:559` … `?transport=` imbriqué » de RC25 n'est **pas** vérifiable ici ; la ligne citée (`wk_RTCPeerConnection.cpp:558`) peut tester autre chose (ex. rejet de toute query non vide sur une URL à chemin opaque, ou de `transport` en majuscules).

## Hypothèses classées
1. **(probable, non prouvé)** URL serveur conforme → sanitiseur no-op ; le rejet vient d'une règle WebKit autre que le double `?`. Preuve requise : l'entrée de journal `rtc / config avant traitement` (et `erreur constructeur`) de `diagnostics.log`. Attention : `redactSecrets` masque `username`/`credential` mais les `urls` restent visibles → elles suffisent à trancher.
2. **(possible)** Forme limite non couverte : query vide `?`, fragment. Corrigées en RC28 (bénéfice non démontré).
3. **(improbable)** Wrapper non appelé : écarté par (a)+(b). Reste un cas hors code : build servi sans `main.tsx` mis à jour (vérifier que la RC testée contient `03e941cf` et que l'entrée `rtc / config avant traitement` apparaît bien dans le log ; son absence prouverait que le wrapper n'est pas appelé).
4. **(à écarter sur preuve)** Erreur issue d'un autre appel (ex. `RTCPeerConnection` du `ConnectionCheck`, `:38122`) : même constructeur, donc couvert.

## Modifications (non commitées)
- `frontend/src/utils/iceSanitize.ts` : retire le fragment `#…` et un `?` final avant analyse.
- `frontend/src/utils/iceSanitize.rc28.test.ts` (nouveau, 7 cas).
- Résultats : `vitest run src/utils` 66 fichiers / 761 tests OK ; `tsc --noEmit` exit 0. Vitest complet et `pnpm build` non relancés pour ce correctif minime.

## Prochaine action nécessaire (RÉEL)
Récupérer `diagnostics.log` (`app_log_dir`) d'une RC27 en échec et lire les lignes `rtc`. Si `config avant traitement` montre des URL conformes, la piste suivante est côté WebKit (lecture du source 2.54.5 ligne 558) et non plus côté sanitiseur.

Vérifiez les références de code avant de vous y appuyer.
