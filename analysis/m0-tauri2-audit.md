# M0 — Audit et préparation de migration Tauri 2

## Résumé décisionnel

La direction est cohérente avec l'architecture upstream : le desktop Electron charge le client web React, et non une UI Electron spécifique. Le portage recommandé conserve donc `packages/web` comme UI et remplace le shell `packages/desktop` par Tauri 2. Le protocole REST/WS n'a pas à changer. L'ADR-0007 formalise cette direction et remplace la proposition Iced d'ADR-0001.

Le workspace Rust contient déjà les briques réutilisables, mais la migration n'est pas fonctionnelle à ce stade : le dossier `src-tauri/` nouvellement préparé est un shell vide, `frontend/` est un placeholder et les commandes IPC, les plugins, le keyring mobile, la capture média et les builds multiplateformes restent à implémenter/valider. Aucun build Tauri multi-OS n'est déclaré réussi dans cet audit.

## Sources et limites de l'audit

- Code upstream local en lecture seule : `/home/ai/projects/backspace-upstream`, commit demandé `c3290e3c8c1077dbaefc71d215113406096eaafe`.
- Source native Electron : `packages/desktop/src/main.ts`, `preload.ts`, modules voisins, `packages/desktop/package.json`.
- Frontend : `packages/web`; contrats partagés : `packages/shared`.
- Compatibilité Tauri : documentation officielle Tauri 2 consultée le 18/12/2026. La matrice plugins et WebView évolue : figer les versions et refaire la vérification au moment d'ajouter chaque plugin.
- Les références ligne:ligne dans les chemins `crates/...` sont le dépôt Rust actuel ; les chemins `packages/...` sont le clone upstream.

## Crates Rust réutilisables

| Crate actuelle | État observé | Rôle dans le port Tauri |
|---|---|---|
| `backspace-protocol` (`crates/protocol/src/lib.rs:1-23`) | DTO REST, événements WS, auth, erreurs, social, recherche, voix et admin réexportés | Contrats sérialisés des commandes IPC et événements; conserver ces types comme source de vérité client/serveur. |
| `backspace-transport` (`crates/transport/src/http.rs:60-129`, `crates/transport/src/ws.rs:74-89`) | Client HTTP Bearer, REST, tus, WebSocket avec handshake, heartbeat et reconnexion | Appels réseau côté Rust; aucun fetch direct du renderer pour les parcours migrés. |
| `backspace-core` (`crates/core/src/lib.rs:1-29`) | Stores métier et ports `Backend`/`Connector`; ingestion et état | État partagé entre commandes Tauri, tâches WS et notifications; isoler par compte/origine. |
| `backspace-secrets` (`crates/secrets/src/store.rs:3-12,24-58,105-131`) | Keyring Windows/macOS; backend natif absent Linux et autres OS ⇒ `Unavailable` | Réutilisable desktop sur Windows/macOS sous contrôle d'erreur. Pas encore utilisable de façon portable sur Linux/Android/iOS. |
| `backspace-media` (`crates/media/src/lib.rs:1-19`, `crates/media/src/sdk.rs:1-24`) | Pipeline et connecteur LiveKit derrière feature `sdk`; code précise que WebRTC exige clang et que les événements sont ignorés | Réutilisable comme service, mais traitement audio/vidéo, capture et packaging WebRTC nécessitent un spike par OS. |
| `backspace-ui` (`crates/ui/Cargo.toml:10-13`) | Interface Iced présente | Ne pas supprimer pendant le port. Elle est legacy/transition et ne remplace pas le frontend React cible. |
| `backspace-app` (`crates/app/src/chat.rs:247-309,357-360`) | Login/register, WS, adapteur `Connector`, démarre Iced; CLI séparée | Réutiliser les mécanismes de session/adaptateur en les extrayant vers une API service. Ne pas embarquer le CLI comme point d'entrée Tauri. |

### Détails fonctionnels et limites à résoudre

- Le transport définit HTTPS obligatoire hors localhost, Bearer dans les requêtes et routes login/register (`crates/transport/src/http.rs:68-93,106-129`). La session WS est établie sur `/ws`, envoie Auth, attend Ready, puis applique events/Ready aux stores (`crates/app/src/chat.rs:247-284`).
- Le shell doit porter l'état de session côté Rust et exposer seulement les données/opérations nécessaires au webview. Éviter de retourner le JWT au renderer et ne jamais l'inclure dans un événement ou une erreur IPC.
- Le stockage keyring n'est pas encore une base multiplateforme : l'implémentation retourne `Unavailable` en dehors de Windows/macOS (`crates/secrets/src/store.rs:34-58,105-131`). Sur mobile, concevoir une abstraction avec implémentations Keychain/Android Keystore vérifiées, ou garder l'auth persistante désactivée; Stronghold est un stockage chiffré, pas une intégration identique au keyring OS.
- Le CLI actuel a explicitement désactivé login/register/connect tant que le stockage n'est pas jugé sûr (`crates/app/src/run.rs:19-35`). Cette constante n'est pas une preuve de disponibilité du keyring sur les cibles Tauri.
- `media` expose LiveKit optionnel; le `Cargo.toml` marque `sdk` opt-in (`crates/media/Cargo.toml:8-20`). L'adaptateur actuel ignore encore les événements LiveKit et n'est pas l'équivalent complet de la voix Electron/Web.

## Cartographie Electron → Tauri/Rust

Les numéros de ligne désignent les implémentations upstream, pas une spécification abstraite.

| Fonction Electron / preuve upstream | Port recommandé | Réutilisation/limite actuelle |
|---|---|---|
| Fenêtre principale, taille/position, titre, chargement de l'instance et durcissement webPreferences (`packages/desktop/src/main.ts:356-385,395-429`) | `tauri.conf.json`, gestion lifecycle Rust; autoriser seulement le frontend embarqué et origins explicitement nécessaires | La fenêtre Tauri existe dans le scaffold; persistance bounds, picker d'instance et navigation policy à faire. Webview distant non fiable : ne pas charger arbitrairement l'instance serveur dans le frame privilégié. |
| Pont `window.backspace` via `contextBridge` et IPC (`packages/desktop/src/preload.ts:1-27,117-160`) | Adaptateur TypeScript fin `invoke`/events vers commandes Tauri; commandes Rust typées par famille | Pas de bridge existant. Migrer consommateur web par petites tranches, éviter le global IPC permissif. |
| Notifications et badge (`main.ts:545-565,636-657`) | `tauri-plugin-notification` + commande métier Rust; badge séparé selon OS | Plugin officiel avec support desktop/mobile, mais Windows exige une application installée pour notifications natives. Vérifier interaction/click sur chaque cible. |
| Minimize/maximize/close (`main.ts:659-673`) | API fenêtre Tauri core, invocation/permissions minimales | À porter; règles « close = hide » et cycle de vie tray détaillés dans le shell Electron. |
| Tray/menu (`main.ts:527-543`) | API Tauri tray/menu en desktop, conditionnée par OS | Pas une fonction mobile. Tester l'API tray sur Linux (environnements/panels différents) et macOS. |
| Deep link `backspace://`, réception macOS et second instance Windows/Linux (`main.ts:1201-1211,1243-1269`) | Plugin `deep-link` + `single-instance`; valider host/path/query dans Rust avant routage | Support plugin annoncé sur les cinq OS. Schémas/domaines mobiles doivent être enregistrés statiquement; enregistrement runtime non pris en charge sur Android/iOS/macOS. |
| Persistance URL d'instance (`main.ts:685-710`, `packages/desktop/src/instanceUrl.ts`) | `core` + config locale écrite atomiquement et validée via `Origin` | `Origin` existe, mais la config atomique/picker et modèle multi-instance doivent être reliés. |
| Auto-start/login item (`main.ts:243-288,856-938`) | Plugin officiel `autostart` si son comportement cible correspond, sinon adapteur par OS | Vérifier les options « start minimized » et sandbox/package; ce comportement n'est pas homogène mobile. Non implémenté dans les crates. |
| Raccourcis globaux/portail Linux/accessibilité (`main.ts:940-953`, `packages/desktop/src/keybindManager.ts`, `globalShortcutsPortal.ts`) | `tauri-plugin-global-shortcut` desktop; permission/capability limitée | Plugin documenté desktop seulement. Wayland passe par portail et ne garantit pas l'équivalent du hook X11/Windows; accessibilité macOS exige autorisation utilisateur. Mobile : aucun équivalent global. |
| Détection d'activité (`packages/desktop/src/activityDetector.ts`, IPC dans `preload.ts:130-136`) | Service Rust optionnel/commandes événementielles, uniquement après définition du modèle de confidentialité | Aucun équivalent générique sûr multiplateforme. Pas de plugin Tauri retenu; scans de processus doivent rester opt-in et par OS. |
| Mises à jour et état/capability (`main.ts:1043-1073`, `preload.ts:30-72`) | `tauri-plugin-updater` + signature obligatoire et canal de release défini | Plugin disponible desktop; signature vérifiable requise. iOS/Android suivent les stores et non le même auto-update de binaire. Pas configuré ici. |
| Capture d'écran/fenêtre + sélecteur + garde (sender/focus/cache) (`main.ts:600-623,795-848,1313-1379`) | API mediaDevices du webview + permission native/capture OS, ou plugin dédié revu; filtre côté Rust | Aucun équivalent direct garanti dans le plugin catalogue étudié. Portage de la sélection, permissions système, Audio loopback et protection anti-enumérations à faire séparément. |
| Audio système Linux/loopback (`main.ts:819-838,1215-1223`) | intégration PipeWire/PulseAudio/portal spécifique Linux, probablement extension native | Pas portable par une commande Tauri générique; la fonction doit être dégradée explicitement ailleurs. |
| Règles navigation/new window/origines fédérées (`main.ts:488-524,675-683`) | politique Rust `on_navigation` + ouverture externe explicite; allowlist en provenance d'état validé | À recoder et tester contre webviews embarquant du contenu distant. Ne pas autoriser les URL fédérées à invoquer toutes les commandes natives. |
| Recovery/boot stall (`preload.ts:165-182`, `main.ts:955-968`) | état Rust + events Tauri | Pas d'équivalent actuel dans `core`; fonction desktop à porter après auth/lifecycle. |

## Dépendances Electron → équivalents envisagés

Sources versions/dépendances : `packages/desktop/package.json:1-37`, `packages/web/package.json:1-55`.

| Upstream | Rôle | Cible Tauri 2/Rust | Décision M0 |
|---|---|---|---|
| `electron` 43.x, `electron-builder` 26.x | Shell, fenêtre, packaging desktop | `tauri` 2, `tauri-build` 2, CLI Tauri | Squelette ajouté; versions Cargo laissées sur la branche `2` à résoudre/pinner dans Cargo.lock à l'étape build vérifiée. |
| `contextBridge`/`ipcRenderer` | API renderer↔main | `@tauri-apps/api` (`invoke`, events), commandes Rust | Pas de commande métier exposée dans le squelette. |
| `electron-updater` | Mise à jour auto | `tauri-plugin-updater` | À ajouter après choix des clés/canaux/signature; signature non optionnelle côté Tauri updater. |
| `uiohook-napi`, `dbus-next` | Hooks clavier et portails raccourcis | `tauri-plugin-global-shortcut` pour base desktop; backend portail séparé | Pas équivalent complet, en particulier Wayland. |
| Electron Notification/tray/dialog/shell | Intégration OS | Plugins notification/dialog/opener et APIs core/menu/tray | Permissions explicites; support OS vérifié fonction par fonction. |
| `@vencord/venmic` + APIs Electron de capture | Audio/écran | WebRTC WebView, plugin/API OS et crate media | Pas de substitution 1:1; prototype capture doit précéder une promesse de parité. |
| React 18, React Router 7, Zustand 5, Vite 8 | UI upstream | Même frontend web, build Vite consommé comme `frontendDist` | Réutilisation prévue. Ne pas recopier/réécrire les styles et composants. |
| `livekit-client` 2.22 | Client média du web renderer | WebRTC/WebView existant d'abord, `backspace-media` pour intégration native progressive | Compatibilité WebRTC par WebView et permissions micro/caméra à tester. |

## Compatibilité des plateformes, plugins et WebView

Tauri 2 documente les cibles Windows, Linux, macOS, Android et iOS. Les cibles sont supportables par architecture Rust, mais cela ne garantit pas que toutes les dépendances natives/plug-ins, l'OS minimum ou le packaging soient identiques.

| Cible produit | WebView/runtime | Évaluation M0 |
|---|---|---|
| Windows x64 | WebView2 basé Chromium; installateur Tauri peut installer le runtime si absent sur versions antérieures à Windows 11 | Cible plausible. Tester WebView2 bootstrapper/fixed runtime, MSVC et notifications/installateur. |
| Windows ARM64 | WebView2 basé Chromium; cible Rust `aarch64-pc-windows-msvc` | Cible plausible, mais valider chaque dépendance native ARM64 (LiveKit/WebRTC, keyring, plugins) et fournir runner/build natif ou cross-build testé. |
| Linux x64 | WebKitGTK (`webkit2gtk`) fourni par l'OS/distribution | Cible documentée avec dépendances système. Paquets doivent déclarer WebKitGTK; valider distributions, GTK/AppIndicator, Portals/Wayland, audio. |
| Linux ARM64 | WebKitGTK + libs natives de la distribution/target | À traiter comme cible distincte: availability de WebKitGTK, cross sysroot et dépendances ARM64 doivent être prouvés par build sur runner ARM64; pas de preuve dans le dépôt. |
| macOS Intel | WKWebView livré par OS Apple | Cible plausible; valider signing, notarisation, permissions microphone/caméra/capture et dylibs. |
| macOS Apple Silicon | WKWebView; Rust `aarch64-apple-darwin` | Cible plausible. Universal binary requiert les deux targets x86_64 et aarch64; vérifier frameworks/plugins. |
| Android | Android System WebView (Chromium, version/provider géré par l'appareil) | Tauri documente Android; build exige Android Studio/SDK/NDK/JDK et target `aarch64-linux-android` pour ARM64. Permissions runtime micro/caméra/fichiers, lifecycle/background réseau et stockage d'identifiants restent à définir. |
| iOS | WKWebView; appareil arm64, simulateurs x86_64/arm64 | Build iOS uniquement sur macOS avec Xcode; appareils nécessitent signature/provisioning. Permissions microphone/caméra, background audio/WS, App Store sont spécifiques. |

Limites web à tester : WKWebView/macOS/iOS et WebKitGTK ne suivent pas forcément la même cadence API que Chromium; Android hérite de la version/provider WebView installée; WebView2 évolue séparément. Tester mediaDevices (micro/caméra), partage d'écran, codecs, notifications, stockage, IME/accessibilité, CSP et authentification sur la plus vieille version WebView supportée, et pas uniquement sur navigateur desktop développeur.

Plugins Tauri candidats (pas encore installés) : notification, dialog, fs, opener, deep-link, single-instance, global-shortcut, updater, window-state, autostart, Stronghold. L'aperçu officiel consulté distingue compatibilité desktop/mobile et liste les limitations; en particulier global-shortcut est desktop, deep-link mobile requiert configuration statique, notification Windows dépend d'une app installée, et les APIs filesystem mobiles sont limitées aux répertoires app. La documentation officielle indique aussi que les plugins qui offrent Android/iOS peuvent nécessiter du code Kotlin/Java et Swift/FFI : un plugin desktop ne doit pas être supposé portable.

**MSRV :** le workspace actuel annonce Rust 1.85 (`Cargo.toml:4-8`). La page officielle de compatibilité des plugins consultée affiche Rust 1.94 comme minimum pour les plugins officiels répertoriés. Ne pas injecter ces plugins dans le workspace avant vérification des versions exactes; relever le MSRV/rust-toolchain en décision commune plutôt que laisser la résolution Cargo échouer tardivement. Le squelette Tauri ne pinne pas encore ces versions et n'a pas été compilé.

## Architecture cible et structure préparée

```text
frontend/                 placeholder local temporaire; sera remplacé par le build web upstream
src-tauri/
  Cargo.toml              application Tauri isolée du workspace historique
  build.rs
  tauri.conf.json         Vite 1420 en dev, frontendDist, fenêtre et CSP de départ
  capabilities/default.json  core:default uniquement
  src/lib.rs              entrée mobile Tauri
  src/main.rs             entrée desktop
crates/
  protocol, transport, core, secrets, media  services Rust existants réutilisés par chemins
  ui, app                                  conservés pendant la migration; pas cibles du renderer final
```

Le package Tauri possède un workspace Cargo propre pour ne pas rendre les builds/test historiques dépendants de WebKitGTK ou du SDK mobile. Il référence les crates existantes via path. À la première intégration du frontend, remplacer `frontend/` placeholder par un artefact buildé depuis la source upstream autorisée; choisir et documenter le mode d'intégration (workspace/submodule/copie reproductible) sans éditer le clone lecture seule.

L'IPC recommandé est par commandes métier explicites, par ex. `auth_login`, `auth_logout`, `session_snapshot`, `channel_list`, `message_send`, `subscribe_events`, `instance_set`; ce sont des noms de travail, pas des API déjà codées. `auth_login` doit renvoyer un résultat sans JWT; `session_snapshot` ne renvoie que l'utilisateur/état. Events: `session_changed`, `ws_event`, `notification_clicked`. Les paramètres sont validés en Rust (`Origin`, DTO protocol, permissions Backspace), les erreurs sont typées/nettoyées, et aucun token/password n'apparaît dans les erreurs/logs.

Le contenu distant de l'instance est considéré non fiable. Le frontend embarqué sert de shell de confiance; les données/URLs d'instances distantes ne doivent pas naviguer dans la fenêtre privilégiée ni obtenir les permissions/capabilities globales. Pas de `shell`, filesystem ou plugin capability dans le scaffold avant justification. La CSP présente est un point de départ à valider avec les origines média/instance; elle ne constitue pas encore une politique de production.

## Gitea Actions — plan, non encore configuré

Aucun workflow Gitea/GitHub Actions projet n'a été trouvé dans les chemins inspectés. Cible proposée, à implémenter seulement après stabilisation des versions :

1. CI par changements Rust/frontend : format/lint/tests crates réutilisées, lint/build frontend, build `src-tauri` Linux x64 avec dépendances WebKitGTK documentées; artifacts de diagnostic.
2. Jobs natifs séparés : Windows x64/ARM64, Linux x64/ARM64, macOS x64/arm64 (macOS runner), Android ARM64, iOS device/simulateur sur macOS. Ne pas vendre cross-compilation comme validée si les plugins natifs ou SDK manquent.
3. Release : tags alpha seulement, provenance/sha256 des artefacts, clés de signature et secrets de publication fournis par secrets Gitea, jamais dans le dépôt. iOS signing/notarisation et Android signing réservés aux jobs contrôlés.
4. Cache Cargo/npm segmenté par OS/target et `Cargo.lock`; vérifier licenses/SBOM et reproductibilité des versions plugins.

Le serveur CI doit fournir clang/WebKitGTK/GTK/AppIndicator côté Linux, MSVC et WebView2 côté Windows, Xcode/Swift/CocoaPods côté Apple, Android SDK/NDK/JDK côté Android. Les exigences Tauri officielles de dev/build détaillent ces paquets; leurs versions doivent être épinglées à la configuration réelle des runners Gitea.

## Ordre de migration recommandé

1. Découpler un service de session des entrées CLI/Iced; tests de contrats IPC et stockage sécurisé.
2. Intégrer le build React upstream inchangé dans Tauri en gardant la web app/browser fonctionnelle; adapter le bridge `window.backspace` en façade compatible, puis remplacer ses méthodes module par module.
3. Auth, keyring et multi-instance; valider qu'aucun token ne transite vers JS/logs et documenter les plateformes où le stockage sûr n'existe pas.
4. Fenêtre, navigation, config d'instance, deep links, single-instance, notifications/tray, lifecycle et autostart desktop.
5. Capture micro/caméra/écran et LiveKit, tests réels sur chaque WebView et OS; limiter les capabilities aux demandes utilisateur visibles.
6. Updater signé, builds natifs, signatures, notarisation et workflow Gitea après preuve par matrice.
7. Retirer Electron et l'Iced d'exécution uniquement quand les tests de parité UX/native sont validés; conserver les crates métier et le protocole.

## Sources officielles Tauri consultées

- Matrice et catalogue plugins : <https://v2.tauri.app/plugin/>
- Modèle de processus et frontière privilège/IPC : <https://v2.tauri.app/concept/process-model/>
- Versions WebView2/Android WebView/WebKit : <https://v2.tauri.app/reference/webview-versions/>
- Prérequis desktop/mobile (Linux, Windows, macOS, Android SDK/NDK/JDK, Xcode) : <https://v2.tauri.app/start/prerequisites/>
- Permissions/capabilities : <https://v2.tauri.app/security/capabilities/> et <https://v2.tauri.app/security/permissions/>
- Deep linking : <https://v2.tauri.app/plugin/deep-linking/>
- Notifications : <https://v2.tauri.app/plugin/notification/>
- Global shortcut : <https://v2.tauri.app/plugin/global-shortcut/>
- Stronghold (base chiffrée, à distinguer du keyring OS) : <https://v2.tauri.app/plugin/stronghold/>
- Signature updater : <https://v2.tauri.app/plugin/updater/>
- Implémentation de plugins mobiles Kotlin/Swift : <https://v2.tauri.app/develop/plugins/develop-mobile/>

## Vérification de ce livrable

- Analyse faite sur les sources locales du dépôt upstream et les crates présentes; aucune modification de `/home/ai/projects/backspace-upstream`.
- Le squelette `src-tauri/` a été ajouté, mais compilation Tauri et builds multi-plateformes non vérifiés dans cette passe; les prérequis WebView/SDK et versions MSRV doivent être validés sur runners.
- `frontend/index.html` est un placeholder visible, pas une réutilisation frontend aboutie.
- Aucun workflow CI, plugin natif, commande IPC métier, test d'intégration Tauri, binaire ni signature n'a été livré à ce stade.
