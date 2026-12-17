# Guide utilisateur

Le client se lance en ligne de commande ; une fenêtre graphique minimale (espaces, canaux,
messages) s'ouvre avec `chat`. Une instance se désigne par son URL (`https://…` ; `http://`
n'est accepté que pour `localhost` et `127.0.0.1`).

## Commandes

| Commande | Effet |
|---|---|
| `backspace register --instance URL --username NOM [--invite CODE] --password-stdin` | Crée un compte (code d'invitation si l'instance l'exige). |
| `backspace login --instance URL --username NOM --password-stdin` | Se connecte et enregistre le jeton dans le trousseau du système. |
| `backspace connect --instance URL [--timeout S] [--stay]` | Ouvre la connexion WebSocket ; `--stay` la maintient. |
| `backspace chat --instance URL` | Ouvre la fenêtre : espaces, canaux, messages, envoi, historique. |
| `backspace logout --instance URL` | Supprime le jeton enregistré. |
| `backspace --version` | Affiche la version. |

Le mot de passe se passe sur l'entrée standard (`--password-stdin`), jamais en argument :

    printf '%s' "$MOT_DE_PASSE" | backspace login --instance https://exemple.org --username alice --password-stdin

## Langue

Les messages d'erreur suivent `LC_ALL`, `LC_MESSAGES`, `LANGUAGE` puis `LANG` : français si la
locale est `fr…`, anglais sinon. Le français couvre une partie du catalogue ; le reste s'affiche en
anglais. Le texte de l'interface graphique est en français.

## Ce que le client ne fait pas encore

Voir `docs/RELEASE_CHECKLIST.md` : pas d'écrans pour les messages privés, l'amitié, la présence,
la recherche, l'administration ni les réglages ; pas de voix ni de vidéo réelles ; pas de
connexion simultanée à plusieurs instances.

## Aide

Questions sur l'usage de l'IA dans ce projet : canal Teams « R&D – IA ».
