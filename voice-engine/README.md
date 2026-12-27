# Moteur vocal Linux

`peervox-voice` tient les appels de l'application sous Linux : micro, sortie son, caméra, écran et
vidéos reçues, avec le SDK Rust de LiveKit (libwebrtc) et GStreamer, sans WebKitGTK.

L'application (`src-tauri/src/voice.rs`) le lance depuis son propre dossier. Il écrit
`{"port","key"}` sur sa sortie, attend l'interface sur `ws://127.0.0.1:PORT/CLÉ` et s'arrête quand
son entrée standard se ferme. Côté interface, `frontend/src/nativeVoice/` lui donne la forme d'une
`Room` de livekit-client : le reste du code d'appel est commun à toutes les plateformes.

- Messages : requêtes `{id, op, …}` (l'énumération `Op` de `main.rs`), réponses `{id, ok | error}`,
  événements `{ev, …}`. Les images arrivent en binaire : 16 octets d'en-tête, puis Y, U et V.
- Absent ou en panne au démarrage : l'appel reste dans la WebView. `PEERVOX_VOICE_ENGINE=off` force
  ce repli, un chemin désigne un autre moteur.
- Mémoire : il s'arrête s'il reste moins de 1 Go à la machine.

## Construire

```sh
./sdk.sh                                  # livekit et webrtc-sys publiés (empreintes vérifiées) + sdk.patch
CXX=clang++ cargo build --release --locked  # clang >= 21, imposé par la libc++ de libwebrtc
```

`tauri dev` le cherche à côté de l'exécutable ; sinon, `PEERVOX_VOICE_ENGINE=/chemin/peervox-voice`.
La CI (`voice-engine.yml`) le construit sous Debian 12 pour tous les paquets. Dependabot ne le suit
pas : ses dépendances ne se résolvent qu'après `sdk.sh`.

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
