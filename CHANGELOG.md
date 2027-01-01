# Changelog

Toutes les modifications notables de ce projet sont documentées dans ce fichier.
Format inspiré de Keep a Changelog + Semantic Versioning.

## [1.0.0-rc.59]

### Mises à jour
- « Mettre à jour maintenant » fonctionne aussi pendant un appel vocal : la mise à jour s'installe et l'application redémarre, ce qui coupe l'appel.

### Android et iPhone (test)
- Toutes les options sont réunies sur l'écran Profil, en groupes (utilisateur, application, administration). La roue crantée et les entrées en double disparaissent.
- Le panneau « Desktop » s'appelle « App » sur téléphone (mises à jour, canal, instance). Les raccourcis clavier et le démarrage à la connexion n'y apparaissent plus.

## [1.0.0-rc.58]

### Android
- Le son des appels sort par le haut-parleur. Dès que le micro s'ouvrait, Android envoyait le son des autres vers l'écouteur du haut, celui qu'on colle à l'oreille : on n'entendait personne, téléphone en main. Un casque filaire, USB ou Bluetooth garde la main.
- Les boutons de volume règlent le volume des appels.

## [1.0.0-rc.57]

### Android et iPhone (test)
- Le son des autres participants est lu même s'il arrive après avoir rejoint le salon. Android bloquait toute lecture qui ne suivait pas un toucher de l'écran : l'appel restait muet. Si une lecture est malgré tout refusée, elle repart au prochain toucher.
- Plus de périphérique de sortie propre aux partages d'écran sur mobile : une seule sortie, celle du téléphone.
- Android : première mise à jour installable depuis l'application, sans désinstaller, pour qui a installé la rc.56.

## [1.0.0-rc.56]

### Micro (Linux et macOS)
- L'indicateur de niveau des réglages dépasse enfin la barre d'activation vocale, et l'anneau vert autour de l'avatar ne clignote plus. Pendant un appel, la mesure du moteur natif était écrasée plusieurs fois par seconde par un « silence » venu de l'interface.
- Les barres du micro dans la barre latérale (panneau d'entrée) suivent la même mesure : elles restaient vides pendant un appel et étaient bridées par le volume d'entrée. Elles passent au vert quand la voix est détectée.

### Android
- L'APK est signé avec la clé de release PeerVox. Désinstaller une dernière fois la version précédente (signée avec une clé jetable) avant d'installer celle-ci ; les versions suivantes s'installeront depuis l'application.

### Linux
- Push-to-talk sous Wayland : portail des raccourcis globaux adapté à ashpd 0.14.

### Sécurité et maintenance
- zbus 5.19.3 et 6.12.0 : avis de sécurité RUSTSEC-2026-0752 corrigé (interblocage D-Bus).
- Ancien client natif Iced retiré du dépôt, ainsi que deux dépendances de l'interface jamais utilisées.
- Dépendances mises à jour (Rust et interface).

## [1.0.0-rc.55]

### Android et iPhone (test)
- On entend enfin les autres participants en appel : le son est lu directement par la WebView. Le volume réglé par participant ne dépasse plus 100 % sur mobile.
- Android : mise à jour depuis l'application. Une fenêtre propose « Update » ou « Later ». « Later » ne vaut que jusqu'à la vérification suivante (au lancement, puis toutes les 4 heures). L'APK téléchargé est vérifié (signature minisign) avant qu'Android demande de confirmer l'installation.
- Android : la mise à jour ne s'installe que si l'ancien et le nouvel APK sont signés avec la même clé. Tant que la clé de release n'est pas configurée, chaque version doit encore être désinstallée avant d'installer la suivante.

### Micro (tous les systèmes)
- Avec l'activation vocale, on n'entend plus la respiration ni le clavier. Le gain automatique les remontait peu à peu jusqu'au niveau de la voix ; il est désormais coupé tant que l'activation vocale est active, et les réglages l'indiquent.
- Linux et macOS : l'indicateur de niveau du micro montre les pics de la voix ; il restait sous le seuil.

### Paquets de test
- Les APK, .ipa et .dmg produits par la CI se téléchargent directement, sans archive zip.

## [1.0.0-rc.54]

### Android et iPhone (test)
- Android : l'application ne se ferme plus en rejoignant un salon vocal ou en prévisualisant la caméra (blocage à la demande d'accès au micro ou à la caméra).
- Le logo PeerVox remplace l'icône par défaut sur Android et iPhone.
- Balayer un message vers la droite pour y répondre (une légère vibration confirme).
- Choix de la caméra avant ou arrière avant de rejoindre, et bouton pour basculer pendant l'appel.

## [1.0.0-rc.53]

### Android et iPhone (test)
- Premiers paquets mobiles joints à la release : APK Android arm64 et .ipa iPhone arm64.
- Android : autoriser l'installation depuis des sources inconnues. Sans clé de release, chaque build est signé avec une clé jetable : désinstaller la version précédente avant d'installer la nouvelle.
- iPhone : la .ipa n'est pas signée. Elle doit être resignée avec un identifiant Apple (Sideloadly, AltStore) tant qu'aucun compte Apple Developer n'est branché.
- Limites connues : jamais testé sur appareil avant cette version ; appels par la WebView (pas de moteur vocal natif) ; pas de notification quand l'application est en arrière-plan ; pas de mise à jour automatique.

### macOS
- .dmg allégé (210 Mo au lieu de 348 Mo) : GStreamer embarqué ne garde que l'architecture de l'application.

### Sécurité
- Outils de build de l'interface mis à jour (minimatch, glob) : avis de sécurité corrigés.

## [1.0.0-rc.52]

### Windows
- Une ancienne interface gardée en cache par WebView2 pouvait s'afficher malgré les mises à jour, sans le bouton AFK par exemple. Ce cache est effacé au démarrage ; la session et les réglages sont gardés.

### Vocal et vidéo sous Linux
- Le moteur vocal ne s'arrête plus en plein appel quand d'autres programmes remplissent la mémoire. L'appel retombait alors sur WebKitGTK, qui pouvait planter au partage d'écran ou à la caméra.
- Un message prévient quand un appel se fait sans le moteur natif.

### macOS
- Les appels passent par le moteur natif, comme sous Linux : anti-écho, suppression de bruit RNNoise et sortie son ne dépendent plus de WebKit, qui basculait tout le son en mode appel.
- Changer de salon ne ferme plus le micro ni la sortie.
- `cargo xtask build-macos` construit le moteur, l'interface et l'application, GStreamer embarqué.
- Le mode appel de macOS n'est plus déclenché : ni par un micro Bluetooth pris par défaut, ni par la WebView quand le moteur manque. Dans ce dernier cas, un message l'indique.
- Trousseau : plus de mot de passe demandé à chaque lancement. Il faut se reconnecter une fois.
- GStreamer 1.28.10 est embarqué dans l'application : plus besoin de l'installer avec Homebrew.
- Application de test arm64 (.dmg) jointe à la release : signature ad hoc, sans Developer ID ni notarisation (premier lancement : clic droit > Ouvrir). Pas encore de mise à jour automatique.
- L'inspecteur web s'ouvre avec Cmd+Option+I.
- Limites connues : le partage envoie l'écran principal, sans choix de fenêtre.

### Tous les systèmes
- Les bannières de profil s'affichent de nouveau dans l'application de bureau.
- Cliquer sur une notification ouvre le canal concerné (Linux, Windows, macOS).
- Mises à jour : la progression du téléchargement ne sollicite plus l'interface à chaque paquet reçu ; sur le canal preview, la vérification interroge les deux canaux en même temps.
- Rejoindre un salon vocal ou écrire dans le journal de diagnostic ne bloque plus les autres actions de l'application pendant le démarrage du moteur vocal.

### Linux
- Les installations .deb et .rpm reçoivent les mises à jour automatiques.
- Wayland : le push-to-talk global passe par le portail GlobalShortcuts ; un message prévient quand il retombe sur X11.
- `install.sh` : nettoyage sûr, empreinte du paquet obligatoire, apt et dnf vérifiés.

### Vocal et vidéo avec le moteur natif (Linux, macOS)
- Quitter un salon pendant la connexion ne laisse plus le moteur dans l'appel, micro ouvert.
- Regarder puis quitter un partage d'écran ou une caméra libère sa mémoire tout de suite, au lieu de la garder jusqu'à la fin de l'appel.
- Son plus régulier : plus d'allocation mémoire à chaque bloc de 10 ms côté micro et sortie.
- Changer plusieurs réglages audio à la suite n'envoie plus une rafale de requêtes au moteur.
- Moins de recalculs de mise en page avec plusieurs vidéos affichées ; la qualité de connexion n'est signalée qu'à son changement.
- Le son système du partage d'écran est signalé indisponible avec le moteur natif.
- Démarrage du moteur : délai porté à 60 s pour le premier scan de GStreamer ; le moteur ne s'arrête plus avant d'avoir annoncé son adresse.
- Linux : la surveillance de la mémoire du moteur est moins coûteuse quand la machine en manque.

### Sécurité
- zbus et zvariant mis à jour (RUSTSEC-2026-0740, RUSTSEC-2026-0741).

## [1.0.0-rc.51]

### Vocal et vidéo sous Linux
- « Connection Info » affiche de nouveau le ping, les pertes, les débits, les définitions et les codecs, mesurés par le moteur natif ; il restait sur « Gathering stats… ».
- Réglages du partage : le codec réellement envoyé (VP8) est indiqué, à la place d'un choix VP9 ou H264 sans effet.
- `diagnostics.log` note les débits et les codecs de l'appel.

## [1.0.0-rc.50]

### Vocal et vidéo sous Linux
- Les appels ne passent plus par WebKitGTK : un moteur natif, `peervox-voice` (SDK Rust de LiveKit, GStreamer), prend le micro, la caméra, l'écran et le son. L'interface ne change pas. Windows et macOS non plus.
- Caméra et partage d'écran ensemble, mis en pause, arrêtés et relancés sans couper le son.
- Vidéos envoyées en VP8, lisible par tous les clients, encodé par le processeur ; l'encodage par la carte graphique viendra ensuite.
- En cas de souci, `PEERVOX_VOICE_ENGINE=off` revient aux appels par WebKitGTK. Les messages du moteur vont dans `diagnostics.log`.
- L'interface peut joindre `ws://127.0.0.1` (Linux seulement) : c'est par là, avec une clé tirée à chaque lancement, qu'elle parle au moteur.
- Limites connues : le son du système n'est toujours pas transmis avec l'écran ; vraie caméra et écho pas encore essayés dans l'application elle-même.

### CI
- Le moteur est contrôlé et construit une fois, puis placé dans les paquets deb, rpm et AppImage, où son démarrage est vérifié.

## [1.0.0-rc.49]

### Vocal et vidéo sous Linux (WebKitGTK)
- Perdre un instant la connexion au serveur vocal ne fait plus planter l'application : la reprise coupait toute la connexion WebRTC, puis l'offre suivante abattait le processus d'affichage. L'appel se reconnecte désormais entièrement, micro, caméra et partage compris.
- Partage d'écran : les images partent enfin. La capture les livre en mémoire graphique (DMABuf), que l'encodeur refuse ; le module GStreamer les convertit, en 1920×1080 au plus, quelle que soit la définition choisie.
- Un écran partagé immobile reste visible, y compris pour qui arrive en cours de route.
- Limites connues : validé avec un écran et une caméra fictifs, pas encore avec une vraie capture KWin. Si le serveur force le client en TCP après un échec, la connexion n'aboutit pas.

### Outils
- Banc `e2e/webkit-media` : faux écran partagé (`portail.py`) et affichage virtuel (`ecran-virtuel.sh`), sans fenêtre sur le bureau.

## [1.0.0-rc.48]

### Vocal et vidéo sous Linux (WebKitGTK)
- Caméra envoyée en pleine définition : le simulcast, qui ne laissait partir que la couche basse (320 px), est coupé pour elle aussi.
- Partage d'écran envoyé en H.264, sans codec de secours, quel que soit le réglage enregistré : annoncer VP9 et VP8 pouvait couper tout l'envoi, micro compris.
- Couper la caméra ou le partage ne coupe plus le micro ni l'autre vidéo (module GStreamer).
- Une reconnexion complète republie micro, caméra et partage sans rester bloquée.
- Limites connues : validé sur un banc LiveKit local avec des images générées, pas encore avec une vraie webcam et une vraie capture. Si le serveur force le client en TCP après un échec, la connexion n'aboutit pas.

### Dépendances
- zbus 6.9.0 (RUSTSEC-2026-0724). Les branches 4 et 5, imposées par des dépendances, n'ont pas de version corrigée : l'avis est ignoré par `cargo audit` en attendant (`.cargo/audit.toml`).

## [1.0.0-rc.47]

### Application
- Jetons des instances distantes rangés dans le trousseau du système, et non plus en clair ; les anciens y sont déplacés à la première lecture. Sans trousseau, ils ne vivent que le temps de la session.
- Le service worker de la version web n'est plus utilisé dans l'application : il pouvait resservir l'ancienne interface après une mise à jour.
- Linux : module GStreamer (voix multiples) réécrit de C en Rust, avec un test WebRTC à deux voix.
- Partage d'écran : le choix des applications dont le son est transmis est repris de PeerVox/PeerVox, mais masqué ici faute de moteur natif.

### Outils
- Nouvel outil `cargo xtask` : cache de compilation, signature, publication, synchronisation avec PeerVox/PeerVox. Il remplace les scripts Python, PowerShell et shell utilisés par GitHub Actions ou à la main.
- Correction et contrôle de l'AppImage Arch portés du shell et de Python vers `cargo xtask arch-appimage` ; `appimagetool`, téléchargé sans empreinte, n'est plus utilisé.

### CI
- Le cache sccache survit aux montées de dépendances et sert à tous les jobs de release.
- Un test ou un lint en échec n'est plus relancé deux fois ; seule une panne de sccache l'est.
- L'EXE portable et l'installeur Windows viennent d'une seule compilation.
- Un tag passe les mêmes contrôles qu'une pull request, en parallèle des paquets.
- `cargo-audit` et `cargo-xwin` sont téléchargés (empreinte épinglée) au lieu d'être compilés.
- Workflows Gitea et leurs cinq scripts shell retirés : GitHub Actions les remplace.

### Dépendances
- react-i18next 18, Vitest 5, sha2 0.11, LiveKit 0.15 (fonctionnalité `sdk`, non livrée) ; actions GitHub checkout 7, upload-artifact 7, download-artifact 8.
- `overrides` pnpm déplacés dans `frontend/pnpm-workspace.yaml`, où Dependabot les lit : ses pull requests npm ne sont plus refusées à l'installation.

## [1.0.0-rc.46]

### Dépendances
- Vite 8.4.5, Tokio 1.55, greffons Tauri, i18next 27, jsdom 31, TypeScript 7.
- Vulnérabilités modérées de `glob` et `minimatch` corrigées.

### CI
- CI et builds sur les runners auto-hébergés, avec cache de compilation sccache.

## [1.0.0-rc.45]

### Mise à jour automatique
- Le client cherche les mises à jour seul : 10 s après le démarrage, puis toutes les 4 h.
- Une version rc suit les rc suivantes, puis passe à la version stable.

### Stabilité et taille
- Connexion temps réel : plus de blocage à l'ouverture ou à l'envoi ; le délai de reconnexion redescend après une connexion stable.
- Binaire compilé avec LTO, environ un quart plus petit.

### Sécurité et CI
- Dependabot, contrôle des pull requests, audit de `src-tauri` et blocage sur les vulnérabilités critiques npm.

### Synchronisation avec PeerVox/PeerVox
- Branche `rc` (97b23035) : noms des versions nightly reconnus.

## [1.0.0-rc.44]

### Installation et mise à jour
- Installeur Linux en une commande (`install.sh`).
- La mise à jour intégrée lit les manifestes sur GitHub. Elle ne fonctionne qu'une fois le dépôt public.

## [1.0.0-rc.43]

### Synchronisation avec PeerVox/PeerVox
- Client web synchronisé avec le dépôt principal (main, 2eb8dd3e) ; nouvelle procédure `scripts/sync-upstream.py`.
- Icônes de l'application au logo PeerVox.
- Identifiants internes renommés en PeerVox (binaire, paquets, variables `PEERVOX_*`).

## [1.0.0-rc.42]

### Chaîne de build
- Builds GitHub sur les runners GitHub, sans cache pour le moment ; place disque libérée avant l'empaquetage.

## [1.0.0-rc.41]

### Chaîne de build
- Builds GitHub sur le runner auto-hébergé avec cache `sccache` ; place disque réduite.

## [1.0.0-rc.40]

### Nouveau nom
- L'application s'appelle PeerVox (fenêtre, interface, fichiers publiés). Elle reste dérivée de Backspace, de Jannis Braun.
- L'identifiant d'application ne change pas : réglages et session sont conservés.

## [1.0.0-rc.39]

### Vocal sous Linux
- Les serveurs TURN UDP sont désormais utilisés comme serveurs STUN : WebKitGTK retrouve son adresse publique sans le plantage de librice. Les réseaux qui imposent un relais TURN restent non pris en charge.
- Limite connue : la coupure de la réception et le partage d'écran non transmis, observés en appel, ne sont pas corrigés.

## [1.0.0-rc.38]

### Démarrage
- La roue de l'écran de chargement ne doit plus rester figée (animation CSS).

## [1.0.0-rc.37]

### Démarrage et mise à jour
- Un écran de chargement remplace l'écran noir à l'ouverture.
- Première version dont les fichiers de mise à jour doivent être signés (secrets de signature ajoutés à la CI).

## [1.0.0-rc.36]

### Linux et mise à jour
- Rejoindre un salon vocal ne fait plus planter l'application : les serveurs TURN sont de nouveau retirés sous WebKitGTK (segfault dans librice). Limite : un réseau qui impose un relais TURN ne peut pas établir le vocal.
- L'AppImage Arch demande sa propre variante lors d'une mise à jour.
- La version affichée par l'application correspond à celle publiée (elle restait à rc.30).

## [1.0.0-rc.35]

### AppImage Linux
- Le partage d'écran ne plante plus : le module GStreamer PipeWire est embarqué.
- Les correctifs natifs de la rc.34 (toutes les voix audibles, pas de gel à la fermeture) sont réellement chargés : l'AppImage ignorait leur chemin.

### Frontend — survol vocal et spectateurs
- Survol d'un espace : indicateur vocal au coin + carte de membres en voice (5 avatars + « +N », placeholders de chargement, Escape, mobile = tooltip seul).
- Badge des spectateurs de partage d'écran (StreamWatchersBadge) sur les tuiles de flux.
- Escape ferme l'aperçu d'image (ImagePreview).
- Permission shell `toggle_devtools` accordée (inerte hors debug/RC).

## [1.0.0-rc.34]

### Vocal et vidéo sous Linux (WebKitGTK)
- Les pistes micro et caméra publiées arrivent au serveur (renégociation après publication, un seul codec vidéo H.264, simulcast coupé, changement de micro sans republication).
- Les voix des autres participants sont audibles, toutes et pas seulement la première (lecture par élément `<audio>` et module GStreamer embarqué qui réattribue les pistes).
- La fermeture d'une connexion pendant un relevé de statistiques ne fige plus l'application.
- Le journal de diagnostic et le raccourci des outils de développement sont autorisés ; un relevé WebRTC y est écrit toutes les 5 s pendant un appel.
- Limites connues : affichage des vidéos reçues intermittent, volume plafonné à 100 %, TURN toujours désactivé. Un débordement sur un partage d'écran VP9 reçu reste à analyser. Correctifs non validés sur AppImage.

## [1.0.0-rc.30] — 2026-12-22

### Vocal sous Linux
- LiveKit utilise deux connexions et conserve la politique BUNDLE initiale de chacune pendant les mises à jour ICE.
- Sous WebKitGTK, le client filtre TURN et TURNS dès la création et à chaque reconfiguration pour éviter le plantage de la collecte ICE observé avec WebKitGTK 2.54.5 et librice 0.4.3. Les serveurs STUN restent disponibles.
- Limite connue — les réseaux qui exigent un relais TURN ne peuvent pas établir le vocal avec ce réglage. Pour tester une version corrigée de librice, compiler avec `VITE_WEBKIT_SKIP_TURN=0`. WebKitGTK reçoit alors les URL TURN sans paramètres.
- Un arrêt de GStreamer dans `sdp_media_from_transceiver` a également été observé après une tentative de reconnexion. Sa cause reste à confirmer.

## [Non publié]

### Ajouté (jalons M3 → M6, état au 17/12/2026)
- Couches protocole, transport et stores : voix/LiveKit, appels DM, social, présence, recherche, sons/notifications, embeds, fédération (registre, peering, epoch, disposition LWW, explore/annuaire), administration, erreurs localisées fr/en.
- Packaging cargo-dist 0.34.0 (4 cibles, SHA-256), logique de comparaison de versions.
- `backspace --version`, guides d'installation et d'utilisation, état des critères V1.0.0 (`docs/RELEASE_CHECKLIST.md`).
- Limites : interface minimale, aucun test contre un serveur réel, binaires non signés, pas de mise à jour automatique.

### Ajouté
- Initialisation du dépôt (squelette documentaire, référence upstream `c3290e3c…`).
- Cartographie Graphify du code client upstream (Phase 1).