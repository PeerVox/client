# Moteur vocal (Linux, macOS)

`peervox-voice` tient les appels de l'application sous Linux et macOS : micro, sortie son, caméra, écran et
vidéos reçues, avec le SDK Rust de LiveKit (libwebrtc) et GStreamer, sans WebKit.

L'application (`src-tauri/src/voice.rs`) le lance depuis son propre dossier. Il écrit
`{"port","key"}` sur sa sortie, attend l'interface sur `ws://127.0.0.1:PORT/CLÉ` et s'arrête quand
son entrée standard se ferme. Côté interface, `frontend/src/nativeVoice/` lui donne la forme d'une
`Room` de livekit-client : le reste du code d'appel est commun à toutes les plateformes.

- Messages : requêtes `{id, op, …}` (l'énumération `Op` de `main.rs`), réponses `{id, ok | error}`,
  événements `{ev, …}`. Les images arrivent en binaire : 16 octets d'en-tête, puis Y, U et V.
- Absent ou en panne au démarrage : l'appel reste dans la WebView. `PEERVOX_VOICE_ENGINE=off` force
  ce repli, un chemin désigne un autre moteur.
- Mémoire : sous Linux, il s'arrête s'il reste moins de 1 Go à la machine et qu'il en prend lui-même
  plus de 2, ou s'il reste moins de 256 Mo.

## Construire

```sh
./sdk.sh                                  # livekit et webrtc-sys publiés (empreintes vérifiées) + sdk.patch
CXX=clang++ cargo build --release --locked  # clang >= 21, imposé par la libc++ de libwebrtc
```

`tauri dev` le cherche à côté de l'exécutable ; sinon, `PEERVOX_VOICE_ENGINE=/chemin/peervox-voice`.
La CI (`voice-engine.yml`) le construit sous Debian 12 pour tous les paquets. Dependabot ne le suit
pas : ses dépendances ne se résolvent qu'après `sdk.sh`.

Sur un Mac, `cargo xtask build-macos` fait tout, application comprise (`docs/BUILD_MACOS.md`).

## Particularités de macOS

- Le micro est lu par `osxaudiosrc`, sans le traitement de voix du système : il change la qualité et
  le volume de tout le son. L'anti-écho, le gain et RNNoise sont ceux du moteur, comme sous Linux.
- Micro du système en Bluetooth : le micro du Mac, sinon un micro USB, est pris à sa place, car le
  casque passerait en mode appel. Un micro choisi dans les réglages est toujours respecté.
- Les périphériques restent ouverts 3 secondes après un appel, pour changer de salon sans coupure.
- Le partage envoie l'écran principal : pas de choix d'écran ni de fenêtre.

## Essayer sans matériel

`MICRO`, `SORTIE` et `CAMERA` remplacent les périphériques par une description GStreamer. Les pages
`moteur.html` (liaison seule) et `appli.html` (vrai code d'appel) de `frontend/e2e/webkit-media`
s'en servent. La fonctionnalité `banc` ajoute les coupures provoquées ; elle n'est jamais livrée.

## Corrigé dans notre copie du SDK (`sdk.patch`), à proposer en amont

- Encodeur VAAPI : tampon de sortie calculé sur 32 bits, négatif au-delà de 5,37 Mpx ; un partage
  4K réservait 4 Go par image.
- Une piste retirée gardait son encodeur (environ 275 Mo par partage relancé).
- Ajout de `LocalVideoTrack::set_encoding_limits` : changer débit et cadence sans republier.

## Limites

- VP8 seulement, encodé par le processeur. H.264 par la carte graphique fonctionne, mais LiveKit
  1.9.11 le refuse à Firefox sous Linux et le SDK Rust ne publie pas de codec de secours.
- webrtc-sys 0.4.2 : décalage indéfini dans l'encodeur VAAPI, contourné par `opt-level = 0`.
- libwebrtc oublie un contexte graphique par partage : en 4K, environ 65 Mo de mémoire graphique et
  65 Mo de mémoire vive à chaque relance, rendus à la fermeture.
- Pas de son du système avec l'écran partagé.
