# Prototype : voix native sous Linux

Tient un appel LiveKit (micro, haut-parleurs, caméra, écran) avec le SDK Rust de LiveKit
(libwebrtc), sans WebKitGTK. Jetable : il sert à décider si l'application passe par là.

- Essai réel : `peervox-media-proto https://INSTANCE`, puis taper les commandes affichées.
- Banc : `peervox-media-proto micro,camera,ecran,-camera` avec `LIVEKIT_URL` et `LIVEKIT_TOKEN`.
- Préparation : `./sdk.sh` télécharge livekit et webrtc-sys (sommes vérifiées) et applique `sdk.patch`.
- Compilation : `clang++` récent obligatoire (essayé : 23) (libc++ de Chromium).

## Constaté (LiveKit 1.9.11, AMD RX 9070 XT, écran et caméra fictifs)

- Micro, caméra et écran 1440p ensemble, encodés par VAAPI ; bascules répétées sans coupure du son.
- Portail lent (7 s de choix, 300 ms de réponse) : l'appel continue pendant le choix.
- Signal perdu : le média continue. Reconnexion complète : environ 1 s de coupure, pistes republiées.
- Écran 4K : réduit à 2560×1440 avant l'encodeur, mémoire stable. Le programme s'arrête si la
  machine a moins de 4 Go disponibles.

## Corrigé dans notre copie du SDK (`sdk.patch`), à proposer en amont

- Encodeur VAAPI de webrtc-sys : taille du tampon de sortie calculée sur 32 bits, négative au-delà
  de 5,37 Mpx. Chaque image réservait 4 Go de mémoire : un partage 4K a épuisé 31 Go en 4 s.
- livekit : une piste retirée gardait son encodeur (environ 275 Mo par partage d'écran relancé).

## À traiter avant une intégration

- webrtc-sys 0.4.2 : décalage de 32 bits indéfini dans l'encodeur VAAPI, plantage une fois
  optimisé ; contourné par `opt-level = 0` sur ce paquet, à corriger en amont.
- Spectateur Firefox sous Linux (client web, connexion unique) : aucune image en H.264. LiveKit
  1.9.11 y désactive ce codec (« codec is not supported by remote ») et le SDK Rust ne sait pas
  publier de codec de secours. `CODEC=vp8` contourne, en encodage logiciel.
- libwebrtc (binaire) oublie un contexte graphique par partage d'écran : en 4K, environ 65 Mo de
  mémoire graphique et 65 Mo de mémoire vive à chaque relance, rendus à la fermeture.
- Caméra et écran republiés dans la même négociation : passage occasionnel en VP8 logiciel.
- Afficher les vidéos reçues dans l'interface, vérifier l'annulation d'écho, relier les boutons.
