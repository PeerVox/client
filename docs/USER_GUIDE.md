# Guide utilisateur

Le client se lance en ligne de commande ; la fenêtre graphique (connexion, espaces, canaux,
messages, messages privés) s'ouvre avec `chat`. Une instance se désigne par son URL (`https://…` ; `http://`
n'est accepté que pour `localhost` et `127.0.0.1`).

## Commandes

| Commande | Effet |
|---|---|
| `backspace register --instance URL --username NOM [--invite CODE] --password-stdin` | Crée un compte (code d'invitation si l'instance l'exige). |
| `backspace login --instance URL --username NOM --password-stdin` | **Désactivée dans cette préversion** : le jeton ne pourrait pas être enregistré dans le trousseau du système (voir `docs/RELEASE_CHECKLIST.md`, n° 1). |
| `backspace connect --instance URL [--timeout S] [--stay]` | Ouvre la connexion WebSocket ; `--stay` la maintient. |
| `backspace chat --instance URL` | Ouvre la fenêtre sur l'écran de connexion (connexion ou création de compte), puis : espaces, canaux, messages, envoi, historique, messages privés. **La session n'est pas conservée** : le jeton reste en mémoire et il faut se reconnecter à chaque lancement. |
| `backspace logout --instance URL` | Supprime le jeton enregistré. |
| `backspace --version` | Affiche la version. |

Le mot de passe n'est jamais passé en argument. Dans un terminal, il est demandé sans écho ; pour un script, `--password-stdin` lit une ligne de l'entrée standard (sans le drapeau, une entrée redirigée est refusée) :

    printf '%s' "$MOT_DE_PASSE" | backspace login --instance https://exemple.org --username alice --password-stdin

## Fenêtre

- **Connexion / inscription** : instance, nom d'utilisateur, mot de passe (masqué) ; à l'inscription, confirmation du mot de passe et code d'invitation facultatif. Le bouton « Déconnexion » ferme la connexion et efface la session de la mémoire.
- **Espaces et canaux** : la barre latérale liste les espaces, puis les canaux de l'espace choisi ; un point ou un compteur signale les messages non lus.
- **Messages** : la liste s'ouvre sur le dernier message. Pour remonter l'historique, atteignez le haut de la liste ou cliquez sur « Charger les messages plus anciens » (pages de 50).
- **Écrire** : le champ en bas envoie avec Entrée ou « Envoyer » ; il est masqué si vous n'avez pas la permission d'écrire dans le canal.
- **Messages privés** : « ✉ Messages privés » affiche vos conversations (1 à 1 et groupes), les plus récentes d'abord. Un clic sur le nom d'un auteur dans un canal ouvre (ou crée) la conversation avec cette personne ; la liste propose aussi vos amis sans conversation.

## Langue

Les messages d'erreur suivent `LC_ALL`, `LC_MESSAGES`, `LANGUAGE` puis `LANG` : français si la
locale est `fr…`, anglais sinon. Le français couvre une partie du catalogue ; le reste s'affiche en
anglais. Le texte de l'interface graphique est en français.

## Ce que le client ne fait pas encore

Voir `docs/RELEASE_CHECKLIST.md` : pas d'écrans pour l'amitié, la présence, la recherche,
l'administration ni les réglages ; pas de création de groupes, d'édition ni de suppression de
messages, de pièces jointes ni de réactions ; pas de DM avec un utilisateur d'une autre instance ; pas de voix ni de vidéo réelles ; pas de
connexion simultanée à plusieurs instances.

## Aide

Questions sur l'usage de l'IA dans ce projet : canal Teams « R&D – IA ».
