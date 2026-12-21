# RC27 — état AppImage Linux et validation TLS Fedora

## Décision

Le travail Linux continue sur l’AppImage Arch pour RC27. Le Flatpak reste suspendu. L’AppImage n’est pas déclarée validée sur Fedora ni sur une autre distribution tant qu’un testeur n’a pas lancé l’artefact final sur ces systèmes.

## Ce qui est présent dans le workflow

Dans `.gitea/workflows/rc-matrix.yml`, le job `linux-arch` :

- installe `gst-plugin-rsaudiofx` et les paquets GStreamer/WebKitGTK Arch;
- vérifie `webrtcbin`, extrait l’AppImage, ajoute `libgstrsaudiofx.so` et ses dépendances absentes du bundle;
- corrige le chemin du scanner GStreamer, puis reconstruit l’AppImage;
- vérifie sur l’artefact final les plugins GStreamer requis, dont `rsaudiofx` et l’élément `audiornnoise`, avec le scanner et le registre du bundle;
- compare l’API GStreamer du plugin et du runtime embarqué;
- relève la version et le build-id WebKitGTK embarqué et exécute un harness TURN dans WebKitGTK.

Ces contrôles sont des étapes du workflow, pas des résultats d’exécution dans cette passe. Aucun nouveau run RC27 ni artefact final n’a été produit ici.

## TLS/CA : conclusion actuelle

Le warning Fedora `System trust contains zero trusted certificates` n’a pas de correctif prouvé dans le dépôt. Le source de `glib-networking` montre que le backend GnuTLS construit et met en cache sa base de confiance système; le backend GIO est sélectionné via `GIO_USE_TLS`. La documentation GnuTLS décrit le magasin système comme une configuration de build (fichier, répertoire ou module PKCS#11). Aucune de ces sources ne prouve que `SSL_CERT_FILE` est honoré par la version embarquée de `glib-networking`.

Par conséquent, le workflow ne définit pas `SSL_CERT_FILE`, ne désactive pas la validation TLS et n’embarque pas un bundle CA figé. Il faut relever le warning et tester le chemin HTTPS/WSS dans le WebView réel sur Fedora avant de choisir un mécanisme de confiance. La réussite de `curl`, de `reqwest` ou d’un `gst-inspect` ne prouve pas le magasin TLS de WebKitGTK.

## Procédure pour le testeur Fedora

1. Télécharger l’AppImage RC27 et `SHA256SUMS` depuis la pré-release; vérifier le SHA-256 avant lancement.
2. Depuis un terminal Fedora, lancer l’AppImage en capturant les diagnostics :

   ```sh
   G_MESSAGES_DEBUG=all GST_DEBUG=2 ./Backspace-*.AppImage 2>&1 | tee rc27-fedora.log
   ```

3. Dans l’application, ouvrir l’instance de test, se connecter, charger les salons et maintenir une session quelques minutes. Cela exerce TLS HTTPS et WSS depuis le WebView, contrairement à un simple test `curl`.
4. Rechercher le warning TLS et relever les erreurs réseau/WebSocket, sans copier de jeton ou de données d’authentification :

   ```sh
   grep -Ei 'zero trusted certificates|Failed to load TLS database|TLS|certificate|WebSocket|GStreamer' rc27-fedora.log
   ```

5. Fournir l’OS/version, le résultat de connexion, les lignes de diagnostic pertinentes et le SHA-256 de l’artefact. Ne joindre aucun identifiant ni token.

Faire le même démarrage et le même parcours sur Debian/Ubuntu ou une autre distribution Linux. Un test de fumée réussi ne valide pas encore les appels audio/vidéo; ceux-ci restent des tests réels distincts.

## Non vérifié

- Exécution de cette AppImage finale sur Fedora, Debian/Ubuntu et une machine Linux réelle.
- Absence du warning TLS sur Fedora et validation HTTPS/WSS dans le WebView sur Fedora.
- Session vocale, TURN, audio, caméra et partage d’écran réels.
- Exécution du workflow modifié et publication de RC27.

## Sources techniques

- [Code du backend GnuTLS de glib-networking](https://raw.githubusercontent.com/GNOME/glib-networking/master/tls/gnutls/gtlsbackend-gnutls.c) : le backend appelle la création de la base par défaut et journalise son échec.
- [Code de GTlsBackend dans GLib](https://raw.githubusercontent.com/GNOME/glib/master/gio/gtlsbackend.c) : le backend TLS par défaut est choisi via `GIO_USE_TLS`.
- [Documentation GnuTLS sur l’installation pour une distribution](https://www2.gnutls.org/manual/html_node/Installing-for-a-software-distribution.html) : les emplacements du magasin de confiance se configurent lors de la construction de GnuTLS.
- [Documentation Tauri Flatpak](https://v2.tauri.app/distribute/flatpak/) : le runtime GNOME inclut WebKitGTK; cela ne prouve pas l’activation de WebRTC ni le comportement des CA de l’AppImage.

VERDICT: PROBLEMS (plugins GStreamer et contrôles AppImage préparés dans le workflow, mais build RC27 et test TLS réel Fedora non exécutés; aucun correctif CA fiable ne peut être déclaré avant ces preuves)
