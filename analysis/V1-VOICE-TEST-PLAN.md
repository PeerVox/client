# V1 — Plan de test réel du vocal (RC suivante, instance de test)

Date : 19/12/2026. Contexte : `analysis/V1-VOICE-BUG.md` (sortie immédiate du salon vocal, cause non établie ; hypothèses H1 `ws:`/CSP, H2 `LIVEKIT_URL` vide ou `503`, H3 `403` permission).
**Aucun résultat n'est inventé ici : ce document est une procédure. Rien n'est validé tant que les cases du §8 ne sont pas remplies par un humain sur machine réelle.**

## 0. Prérequis et limites

- **Identifiants valides requis, fournis par l'utilisateur** : `~/.config/backspace-clientrs/test.env` est obsolète (`401 invalid_credentials` constaté le 19/12/2026 pour les deux comptes). Prévoir deux comptes distincts sur `https://backspace-test.thelasky.fr` (ci-dessous « Alice » et « Bob »), membres d'un même espace avec au moins un salon vocal et un salon texte. Ne jamais coller les mots de passe dans un chat, un ticket ou un fichier versionné.
- **Matériel** : 2 machines (ou 1 machine + 1 navigateur sur un autre poste) avec micro, haut-parleurs/casque, une caméra ; Windows 10/11 avec WebView2 pour le client RC. Utiliser un casque (sinon écho entre les deux postes).
- **Comptes distincts, sessions distinctes** : ne pas ouvrir le même compte dans deux clients en même temps (cela déclenche `DUPLICATE_IDENTITY`, hypothèse H4, et fausserait le test).
- **Pas de console dans la RC** : `src-tauri/Cargo.toml` déclare `tauri = { version = "2", features = [] }` (pas de feature `devtools`) ; sauf build de debug, les outils de développement WebView2 ne sont **pas** disponibles dans l'exécutable de release (F12 : comportement non vérifié, à essayer et noter). Le diagnostic principal repose donc sur le **toast** et sur `curl` (§3). Une console n'est possible qu'avec un build debug, à demander à Codex.
- Pas de validation possible ici de : audio réel, ICE/TURN, caméra, partage d'écran, PTT. Ils n'ont été testés qu'en jsdom (simulations).

## 1. Préparation (une fois)

1. Installer l'exécutable de la RC (releases Gitea) ; vérifier le SHA-256 contre `SHA256SUMS`.
2. Alice et Bob : première ouverture → écran « Choisir une instance » → saisir `https://backspace-test.thelasky.fr` → continuer. Noter : fenêtre avec décorations natives (réduire/maximiser/fermer visibles).
3. Se connecter. Vérifier que le texte fonctionne (message envoyé par Alice reçu par Bob) : c'est le point de départ du bug (texte OK).
4. Alice ou un admin crée (ou repère) un salon vocal « test-vocal » ; Alice et Bob y ont la permission *Connect* (et *Speak*, *Stream* pour les tests caméra/partage).

## 2. Entrée dans le salon vocal (test pivot)

1. Alice clique « test-vocal ».
2. **Résultat attendu (succès)** : le panneau vocal reste affiché, statut « Voice Connected » (`voice:status.connected`), Alice apparaît dans la liste du salon, aucun toast d'erreur. Noter l'invite de permission micro (Windows : accepter) et si elle apparaît.
3. **Résultat d'échec** : le panneau vocal disparaît aussitôt ; **le correctif affiche maintenant un toast** « Connection Failed — <cause> » (jaune, quelques secondes). **Capturer l'écran immédiatement** (le toast disparaît) ; relancer 2 fois pour confirmer que le texte est stable.
4. Dans tous les cas, noter l'heure (hh:mm:ss) pour recouper avec les journaux du serveur / de LiveKit.

## 3. Trancher les hypothèses

### 3.1 Lecture du toast (sans console)

Format : `Connection Failed — <cause>`.

| Toast | Étape | Hypothèse | Action |
|---|---|---|---|
| « …Voice and video are not set up on this instance. » (`errors:voice_disabled`) | jeton, `503` | **H2** : `LIVEKIT_API_KEY`/`SECRET` absents côté serveur | Corriger la configuration serveur (humain) ; aucun changement client |
| « …You are not allowed to join this voice channel. » (`errors:voice_connect_forbidden`) | jeton, `403` | **H3** : permission *Connect* manquante | Donner la permission au rôle/utilisateur ; retester |
| « …That channel could not be found. » (`channel_not_found`) | jeton, `404` | Salon supprimé/ID erroné | Recharger la liste des salons |
| Message du SDK LiveKit (anglais, ex. « could not establish signal connection … ») | **connexion** | **H1** (CSP `ws:`) **ou** H2 bis (`LIVEKIT_URL` vide → URL invalide) **ou** serveur LiveKit injoignable | Faire §3.2 pour distinguer |
| Aucun toast, panneau vocal disparu | ? | Le correctif ne s'est pas exécuté (autre chemin d'erreur, ex. exception avant `connect`) | Noter ; demander un build debug avec console |
| Toast « …Authentication… »/retour à l'écran de connexion | jeton, `401` | Session expirée (≠ bug vocal) | Se reconnecter |

Le texte exact du message du SDK n'a **pas** été observé ici ; il ne doit pas servir seul à conclure : utiliser §3.2.

### 3.2 Départager H1 / H2 bis avec `curl` (poste de l'utilisateur)

**Fait le 20/12/2026 depuis ce poste** (ne pas refaire aveuglément) : login `alice` OK (200 + jeton) ; `POST /api/livekit/token {channelId: 392620073421090820}` → 200, `url = wss://…` (non vide) ; **Chrome headless + `livekit-client` 2.26.3 avec le même jeton → connexion réussie, stable, déconnexion propre**. Donc H1 et H2 sont écartées pour cette instance ; ce qui reste à vérifier est le comportement **dans la RC Tauri/WebView2** (§2) et l'hypothèse H4.

Avec un **jeton de session valide** (ne pas le partager : le lire dans l'application ou en se connectant par l'API depuis un terminal local) :

```
curl -s -o /dev/null -w "%{http_code}\n" -X POST https://backspace-test.thelasky.fr/api/livekit/token \
  -H "Authorization: Bearer $JETON" -H "Content-Type: application/json" \
  -d '{"channelId":"<id du salon vocal>"}'
```
- `503` → H2 (confirme le toast). `403` → H3. `200` → relancer **sans** `-o /dev/null` et lire le champ `url` (ne publier ni le champ `token` ni le jeton de session) :
  - `url` **vide** → H2 bis : `LIVEKIT_URL` non défini côté serveur.
  - `url` en **`wss://…`** → ni H1 ni H2 ; chercher du côté réseau/TLS/LiveKit (§3.3).
  - `url` en **`ws://…`** ou `http://…` → **H1 confirmée comme cause plausible** : la CSP de l'application (`connect-src` sans `ws:`/`http:`) bloque la signalisation. Transmettre à Codex pour ajout dans `src-tauri/tauri.conf.json` ; décision de sécurité humaine (élargir la CSP) à valider avant application.
- Contre-épreuve H1 : ouvrir la même instance dans un **navigateur** (compte différent) et rejoindre le salon. Si cela fonctionne (avec la même URL LiveKit), la différence est propre au client Tauri (CSP) ; si cela échoue aussi, le problème est côté serveur/LiveKit (H2/réseau).

### 3.3 Si `url` est en `wss://` et l'échec persiste
Relever : certificat TLS du domaine LiveKit valide ? port ouvert (TCP 443/7880) ? UDP/TURN (H5) ? Ces points ne sont pas vérifiables depuis ce dépôt ; consulter les journaux du serveur LiveKit à l'heure noté en §2.4. Raison « réseau » après connexion réussie → le panneau reste, état `network_disconnect` avec bouton de reprise (≠ sortie immédiate).

### 3.4 Console WebView2 (build debug uniquement)
Si un build debug est fourni : ouvrir les outils de développement (clic droit → Inspecter, ou F12), onglet Console, filtrer `[LiveKit]`. Ligne attendue en cas d'échec : `[LiveKit] Voice join failed at stage "token"` ou `"connect"` suivie de l'erreur. Onglet Console : une violation de CSP s'affiche comme « Refused to connect to 'ws://…' because it violates the following Content Security Policy directive: "connect-src …" » — **ce libellé est le comportement standard de Chromium, non observé ici**. Ne copier ni jeton ni URL privée dans un ticket sans les masquer.

## 4. Audio bidirectionnel (après entrée réussie)

1. Alice et Bob dans « test-vocal ». Chacun voit l'autre dans la liste.
2. Alice parle : Bob entend, l'anneau « parle » s'allume sur Alice côté Bob. Inverser.
3. Alice se coupe le micro : Bob n'entend plus, l'icône muet apparaît sur Alice. Alice active « sourdine casque » : elle n'entend plus Bob.
4. Quitter / rejoindre : le salon se vide et se remplit sans erreur, sans son parasite.
**Critères** : latence perçue < ~0,5 s, pas de coupure sur 5 min, pas d'écho avec casque.

## 5. Appel privé (DM)

1. Alice ouvre un DM avec Bob, lance l'appel. Bob reçoit la sonnerie (son : sur macOS l'OGG peut être muet, voir M5) et la notification.
2. Bob accepte : audio bidirectionnel comme §4. Raccrocher des deux côtés. Refuser un appel : Alice voit la fin d'appel.
**Critères** : jeton DM (`POST /api/livekit/token {dmChannelId}`) obtenu, aucun toast d'erreur. Toast `not_dm_member` = problème de droits DM.

## 6. Caméra, partage d'écran, périphériques, PTT

- **Caméra** : Alice active la caméra (invite de permission caméra) ; Bob voit la vignette. Désactiver. Changer de caméra à chaud si deux caméras. Critère : image fluide, pas de crash à l'arrêt.
- **Partage d'écran** : Alice lance le partage (Windows : sélecteur système de `getDisplayMedia`) ; Bob voit le flux ; avec « partager l'audio » (défaut vrai sous Windows, hypothèse WebView2 non vérifiée) Bob entend l'audio système. Arrêter proprement. Noter ce que le sélecteur propose réellement.
- **Périphériques** : Paramètres → Voix : lister micros/sorties ; changer de micro pendant l'appel (Bob entend le changement) ; changer de sortie (si `setSinkId` disponible, sinon le sélecteur est masqué : normal sous WebKit). Débrancher le casque en appel : message « Microphone could not be restored » ou reprise automatique.
- **Push-to-talk** : activer PTT dans Paramètres → Raccourcis. **Sous Tauri, seuls les raccourcis *dans la fenêtre* fonctionnent** (écouteurs DOM `useKeybinds.ts:154-157`) ; le raccourci **global** est absent (`syncKeybinds` renvoie `false`, `tauriBridge.ts`). Tester : fenêtre au premier plan, maintenir la touche → Bob entend ; relâcher → silence ; fenêtre en arrière-plan → PTT inopérant (**attendu, limite connue**, pas un bug de la RC).

## 7. Critères de validation de la RC (vocal)

| Critère | Condition |
|---|---|
| V1 Entrée | Alice et Bob entrent dans le salon sans déconnexion pendant ≥ 5 min |
| V2 Diagnostic | En cas d'échec, un toast explicite apparaît (aucune sortie silencieuse) |
| V3 Audio | Bidirectionnel confirmé dans les deux sens, mute/sourdine corrects |
| V4 DM | Appel privé établi, accepté, raccroché des deux côtés |
| V5 Média | Caméra et partage visibles côté pair (ou limitation documentée) |
| V6 Périphériques | Sélection micro/sortie effective |
| V7 Session | Après toute erreur vocale, la messagerie reste utilisable sans reconnexion |
La RC n'est pas déclarée « vocal fonctionnel » tant que V1–V4 ne sont pas cochées par un humain sur machine réelle ; V5–V6 peuvent être notées « construit, non testé » selon la politique de release M5.

## 8. Fiche de résultats (à remplir par le testeur)

| Test | Date/heure | Machine/OS | Résultat (OK/KO) | Toast exact / remarque |
|---|---|---|---|---|
| §2 Entrée salon | | | | |
| §3.2 curl : statut / `url` (schéma seulement) | | | | |
| §3.2 contre-épreuve navigateur | | | | |
| §4 Audio A→B / B→A | | | | |
| §5 Appel DM | | | | |
| §6 Caméra | | | | |
| §6 Partage d'écran (+ audio) | | | | |
| §6 Périphériques | | | | |
| §6 PTT (fenêtre au premier plan) | | | | |

Vérifiez les références de code avant de vous y appuyer.
