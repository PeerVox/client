# Backspace Client RS — Étude comparative de la stack Rust

**Date de l'étude : 16 décembre 2026.** Toutes les versions citées ont été vérifiées via crates.io / GitHub / sites officiels à cette date. Aucune présomption de version : chaque valeur provient d'une source citée.

---

## 1. Frameworks GUI

### Tableau comparatif (données décembre 2026)

| Critère | Iced 0.14 | egui/eframe 0.38 | Slint 1.19 | Dioxus 0.7 | Tauri 2.13 |
|---|---|---|---|---|---|
| Modèle | Retained, architecture Elm (state/messages/update/view) | Mode immédiat | Markup déclaratif `.slint` compilé | Composants React-like (rsx!) | Webview système (HTML/CSS/JS) |
| Licence | MIT | Apache-2.0 | GPLv3 / royalty-free (desktop/web/mobile) / commerciale (embedded) | MIT | MIT/APACHE |
| Maturité | 0.x ; utilisé par l'environnement COSMIC ; release 0.14 (déc. 2025) majeure | 0.x mais très stable, releases fréquentes | 1.x stable depuis longtemps ; seul des cinq en 1.x | 0.7 (sept. 2025), releases actives (0.7.12, déc. 2026) | 2.x mature, releases fréquentes (2.13, nov. 2026) |
| Rendu | wgpu (+ tiny-skia) | glow/wgpu | Renderers propres (wgpu/Skia) | Webview ou renderer natif GPU (0.7) | Webview (WebView2/WKWebView/WebKitGTK) |
| Win/Linux/macOS | Oui (+ web exp.) | Oui (+ web, Android) | Oui (+ Android/iOS, embedded) | Oui (+ web, mobile) | Oui (+ Android/iOS) |
| Accessibilité | En cours (issue ouverte depuis ~4,5 ans) | AccessKit intégré dans eframe (Win/macOS), actif par défaut | En cours, bonne trajectoire | Limitée | Limitée (dépend du webview) |
| IME (textes composés) | Supporté (0.14 : « Input method support ») | Problèmes IME documentés | Fonctionne (rendu provisoire imparfait selon le survey 2025) | Dépend du moteur | Bon (webview native) |
| Performance (données benchmark zortax) | Très bon : ~22 KB/ram/row, resize 3 000 rows en 14–17 ms, 0 % de refresh manqués ; mais interactions custom par-frame → coût linéaire | Rapide sur petites UI ; redraw complet chaque frame ; ~19 KB/row ; resize 38 ms | Bon | Variable | Dépend du webview ; RAM plus élevée |
| Taille binaire | Moyenne (wgpu+winit) | Moyenne-lourde (eframe tire winit, image, clipboard…) | Petite possible (soft renderer, cible MCU) | Webview = taille OS ; binaire Rust modéré | Petite binaire mais dépendance webview système |
| Écosystème | Grand (COSMIC, apps Rust) | Très grand (Rerun, RustDesk, outils) | Grand côté embarqué, bindings C++/JS/Python | Moyen | Très grand (plugin system) |

### Analyse par framework

**Iced** — Le plus « product-grade » pour un client messagerie riche. L'architecture Elm (messages/update/view) permet de tester la logique UI sans fenêtre, ce qui est précieux pour une app multi-contributeurs qui vit des années. La 0.14 apporte rendu réactif, API `Animation`, smart scrollbars, décodage d'images concurrent, time-travel debugging. Widget set riche (scrollables, pickers, grids, theming). Faiblesses : 0.x (API a bougé entre 0.12/0.13/0.14 — les tutos anciens utilisent l'ancien trait `Application`, aujourd'hui `iced::run(update, view)`), temps de compilation froid en minutes, accessibilité encore en cours.

**egui** — Itération rapide, licence permissive, AccessKit réel sur Windows/macOS. Mais : mode immédiat = redraw complet chaque frame (politique de repaint obligatoire pour ne pas vider la batterie à l'état idle), layout texte riche/pagination/fastidious, IME imparfait (survey 2025), et `eframe` tire un arbre de dépendances lourd (winit, image, clipboard). Plutôt orienté outils/debug qu'app produit grand public.

**Slint** — Seul en 1.x stable. Markup déclaratif compilé à l'avance, bindings Rust/C++/JS/Python, tooling designer (slint-viewer, live preview), targets embarqués. Pour Backspace : bonne qualité d'UI native, bindings deux-sens (`<=>`) élégants. Freins : **licence** (GPLv3 par défaut ; la licence « royalty-free » couvre desktop/mobile/web si l'usage est conforme — à vérifier avant de bâtir dessus ; embedded payant), deux langues à maintenir (markup + Rust), écosystème plus petit. Le passage par un DSL ajoute une couche de génération de bindings entre UI et logique métier.

**Dioxus** — 0.7 a apporté hot-patching, renderer natif GPU, bundle splitting, Radix-UI. Le desktop s'appuie sur une webview (plus léger qu'Electron). Atout : une seule base de code web+desktop+mobile. Freins : maturité 0.x, webview = look non natif, accessibilité limitée, communauté plus petite que egui/Iced côté desktop natif.

**Tauri v2** — 2.13 (nov. 2026), releases très fréquentes, plugin updater avec signatures, bundling MSI/NSiS/Deb/Rpm/AppImage. UI riche et stylable (HTML/CSS/JS), bindings Rust propres. Freins : dépendance aux webviews système (WebView2 sur Windows — installer requis selon builds, WKWebView sur macOS, WebKitGTK sur Linux avec le bug advisory glib corrigé en 2.13), RAM plus élevée qu'un rendu natif, intégration audio/vidéo via IPC plus coûteuse (latence de sérialisation pour des flux média temps réel), lookless natif.

### Verdict GUI

Pour un client de messagerie temps réel riche (liste de messages scrollable, composition riche, animations, voice channels) :

1. **Recommandation principale : Iced 0.14.** Rendu natif GPU (wgpu), performance démontrée sur les gros scrolls (22 KB/row, resize rapide, widget fast path interne pour hover/scroll sans message), API `Animation` native pour les animations, architecture Elm testable, MIT. Les 3 000+ rows de benchmark et le fait que COSMIC (desktop entier) tourne dessus valident la scalabilité pour une liste de messages longue. Risque accepté : 0.x → pinnner les versions, lire les CHANGELOG entre mineures.
2. **Recommandation de repli : egui/eframe 0.38.** Si l'équipe privilégie la vitesse d'itération et l'écosystème plus large, avec AccessKit pour l'accessibilité. Contraintes à gérer : repaint piloté par événements, IME à tester sur les langues CJK.
3. **Slint** n'est écarté que pour la licence à clarifier et la double-langue ; c'est une option sérieuse si une licence commerciale est acceptée ou si le markup DSL convient à l'équipe.
4. **Tauri/Dioxus** écartés pour le cœur : l'IPC webview est un mauvais véhicule pour des flux audio/vidéo/screen temps réel en Rust natif (sérialisation, latence), même si Tauri reste excellent pour un écran de settings ou un portail web.

---

## 2. Runtime async

- **Tokio 1.54.2** (crates.io, publié ~déc. 2026 ; MSRV v1.71). Toujours LE standard : c'est la runtime exigée par le SDK LiveKit Rust (« Tokio is required to use this SDK », README livekit/rust-sdks), par reqwest, par iced (feature `tokio`) et par webrtc-rs (backend `runtime-tokio` par défaut).
- **Alternatives** : smol (léger, synchrone-friendly) ; pour du sans-I/O pur, str0m et rtc (webrtc-rs core) sont runtime-agnostiques. Aucune raison de choisir autre chose que Tokio ici : l'écosystème LiveKit/WebRTC/reqwest est Tokio-first.
- Pattern recommandé : `#[tokio::main]` multi-thread, `tokio::task::spawn_blocking` pour tout ce qui bloque (keyring, capture), channels `tokio::sync` (mpsc pour les événements UI, watch pour l'état de connexion), `tokio-util` pour timers/cancellation.

---

## 3. Réseau

| Composant | Choix | Version vérifiée | Remarques |
|---|---|---|---|
| HTTP | **reqwest** | 0.13.5 (crates.io, sept. 2026) | Default = native-tls ; pour du cross-platform prévisible préférer la feature `rustls-tls` (évitée OpenSSL sur Windows/macOS). Cookies, redirections, middleware propres. |
| Sérialisation | **serde/serde_json** (+ bincode/protobuf pour le protocol) | serde 1.x | Standard de fait ; LiveKit génère son protocole en Rust (crate `livekit-protocol`). |
| WebSocket | **tokio-tungstenite** | 0.30.0 (crates.io, juil. 2026) | Bindings Tokio de Tungstenite ; feature `__rustls-tls` disponible. Alternative moderne : `tokio-tungstenite` reste la référence ; pour du WebSocket haute performance, `fastwebsockets` existe mais l'écosystème LiveKit utilise sa propre couche signaling. |
| Erreurs | **thiserror 2.x** pour les libs, `anyhow` pour l'app | — | Pattern : enum d'erreurs typé par crate (`ProtocolError`, `TransportError`, `AuthError`), `#[from]` pour la chaining. |
| Reconnexion | Schéma : boucle `tokio::select!` avec backoff exponentiel + jitter, ping/pong keepalive, resubscription idempotente, état de connexion exposé à l'UI (`watch::Channel<ConnState>`). LiveKit gère lui-même reconnect/resume dans son SDK (changelog : « perform full reconnect if resume fails », TokenRefreshed). Pour le WS custom : exponential backoff (1s→30s), déconnexion propre (close frame), reprise après `Reconnect` avec token refresh. | — | — |

---

## 4. LiveKit / WebRTC

**SDK Rust officiel : OUI.** `livekit/rust-sdks` (Apache-2.0) publie le crate **`livekit` 0.13.0** (crates.io, 7 décembre 2026 ; releases fréquentes : 0.12.x en nov.–déc. 2026, webrtc-sys 0.4.0 le même jour). Couvre : Windows, macOS, Linux, iOS, Android. Features : tracks receiving/publishing, data channels, simulcast, SVC (AV1/VP9), adaptive streaming, dynacast, **encodage/décodage vidéo matériel** (H.264/H.265 VideoToolbox macOS ; H.264/H.265/AV1 NVIDIA sur Linux ; H.264/H.265 AMD ; Jetson). E2EE (chiffrement de bout en bout), RPC (nouveau crate `livekit-rpc`), audio filters (APM — écho/bruit via WebRTC's AudioProcessingModule, exposé dans `libwebrtc`), **desktop capturer exposé** (libwebrtc 0.3.21 « Expose desktop capturer », 0.3.23 exclude mobile). Tokio requis. Attention : rustflags `.cargo/config.toml` nécessaires au linking ; builds lourds (libwebrtc).

**Alternatives :**
- **webrtc-rs/webrtc 0.21.x** (async, runtime-agnostique, backend Tokio) : v0.21.4 publié le 14 déc. 2026, statut « 1.0 release candidate » (blog webrtc.rs, sept. 2026). ~95 % conformité W3C côté core `rtc`. **Gaps honnêtes** : pas de validation interop navigateur en CI, pas de fuzzing continu ; la congestion control (GCC+pacer) vient de shipper dans 0.21 mais est jeune. Mûr pour P2P/data channels, mais interop navigateur moins prouvée que LiveKit.
- **str0m 0.26.0** (nov. 2026) : Sans-I/O, très performant, mais développé pour un usage **SFU serveur** ; le P2P client est explicitement « moins testé », l'exemple chat n'est pas destiné à la production. À écarter pour un client.

**Verdict LiveKit** : si le serveur Backspace utilise LiveKit (c'est le cas dans l'écosystème Backspace — fédération temps réel), le SDK Rust officiel `livekit` 0.13 est le choix évident : il embarque capture écran (desktop capturer), APM (écho/bruit), E2EE, et le matériel vidéo. Si un WebRTC pur est requis, webrtc-rs 0.21 est l'alternative viable.

---

## 5. Stockage sécurisé des identifiants

- **Crate `keyring`** : écosystème restructuré (open-source-cooperative). `keyring` 4.2.0 (docs.rs) est devenu un « sample app » ; l'architecture actuelle (v5+) repose sur **`keyring-core` 1.1.0** (crates.io, 20 nov. 2026) + crates de stores par plateforme : `apple-native-keyring-store` (macOS Keychain), `windows-native-keyring-store` (Credential Manager), stores Secret Service Linux (DBus) et linux-keyutils, FreeBSD/OpenBSD, Android keystore, db-keystore. Feature `tokio` disponible (zbus).
- **Plateformes** : macOS → Keychain Services ; Windows → Windows Credential Manager ; Linux → Secret Service (DBus) ou kernel keyutils. Couvre les trois OS cibles de Backspace.
- **Recommandation** : utiliser `keyring-core` + les stores natifs (ou la feature `v1` legacy qui fait le choix automatique). Ne jamais stocker les tokens en clair ; pour le refresh token, chiffrer au repos si le store n'est pas disponible (fallback fichier chiffré via `age`/`ring`, avec avertissement utilisateur).

---

## 6. Capture d'écran multiplateforme

| Crate | Version | État | Plateformes | Verdict |
|---|---|---|---|---|
| **xcap** | 0.9.10 (docs.rs) | Actif (Apache-2.0) | Windows 8.1+ (WGC + GDI fallback), macOS (AVFoundation), Linux X11 ✅ / **Wayland non supporté** (table du README), OHOS | Le plus simple pour screenshots ; enregistrement vidéo WIP ; Wayland = trou |
| **scap** (zed-industries/CapSoftware) | 0.0.8 | **Plus maintenu** (rapport rustio : « Not updated for 8+ years » pour scrap ; scap signalé non maintenu, erreurs de compilation PipeWire 0.8 — dev.to) | macOS ScreenCaptureKit, Windows Graphics.Capture, Linux PipeWire | APIs natives modernes mais maintenance incertaine |
| **scrap** | 0.5.0 | **Abandonné** (health 43/100, rustio.net) | via forks RustDesk | À écarter ; RustDesk a migré vers ScreenCaptureKit (issue #17162) |
| **livekit desktop capturer** (crate `libwebrtc` du SDK LiveKit) | 0.3.21+ | Actif, dans le SDK officiel | Windows/macOS/Linux (exclu mobile) | **Recommandé si la stack est LiveKit** : capture intégrée au pipeline WebRTC, frames directement encodables |
| **screencapturekit-rs** | — | Actif | macOS 13+ | Option macOS-only |
| **pinray** | récent (dev.to) | Nouveau, non éprouvé | Toutes | À surveiller |

**Recommandation** : si Backspace Client RS s'appuie sur LiveKit, utiliser le **desktop capturer intégré au SDK livekit** (pipeline direct vers l'encodeur, pas de recopie de frames). Sinon, **xcap 0.9.10** pour la capture simple + un chemin PipeWire/portail dédié pour Wayland (xcap ne le couvre pas). Risque : la capture Wayland reste le point faible de tout l'écosystème Rust.

---

## 7. Audio

- **cpal 0.18.2** (crates.io, 16 août 2026) : I/O audio bas niveau multiplateforme. Backends : WASAPI (+ASIO/JACK optionnels) Windows, CoreAudio macOS (loopback recording 14.6+), ALSA Linux (+JACK/PipeWire/Pulse), AAudio Android, Web Audio WASM. MSRV 1.85. 34M téléchargements, 856 dépendants.
- **rodio 0.23.0** (11 oct. 2026) : lecture/enregistrement haut niveau par-dessus cpal 0.18.2 ; décodage Symphonia (défaut), features mp3/flac/ogg/wav/mp4 ; enregistrement micro (0.22). Utile pour sons d'UI (notifications), pas pour la voix temps réel.
- **Écho/bruit** : ne pas réimplémenter. Le SDK LiveKit embarque WebRTC's **AudioProcessingModule** (APM : echo cancellation, noise suppression, auto-gain — libwebrtc 0.3.11 « Add AudioProcessingModule », 0.3.22 « Expose WebRTC's audio_mixer »). C'est la voie recommandée. cpal/rodio restent pour capture micro hors-LiveKit ou sons d'interface.

---

## 8. Packaging / installateurs / auto-update

- **cargo-dist 0.34.0** (crates.io, 2 nov. 2026) : construit les GitHub Releases multi-plateforme, bundleurs générés : **MSI (WiX), NSiS, Deb, RPM, AppImage, DMG** ; support self-update via `cargo dist selfupdate`. Attention : selon les rapports, le workflow CI produit zip/tarball Windows/macOS ; l'AppImage peut nécessiter un build local (skills.rest) — à valider dans la config générée.
- **Auto-update** :
  - Tauri : plugin updater officiel, bundles signés (détaché, keypair dédié), supporte Deb/Rpm/AppImage/NSiS/MSI (v2.tauri.app). Le plus mûr — mais seulement si Tauri est choisi.
  - App native Rust : cargo-dist + updater custom (vérification de signature minisign/signature de release, manifeste JSON versionné) ou service type CrabNebula (docs.crabnebula.dev, payant/cloud). Pour Iced/egui : pas de plugin officiel — prévoir un module `updater` maison (télécharger archive signée, vérifier signature Ed25519, remplacer le binaire, relancer).
- **Signature de code** : Windows (certificat Authenticode pour MSI), macOS (notarization required — DMG signés + notarized), Linux (signature AppImage/Deb optionnelle).

---

## 9. Structure Cargo workspace recommandée

```
backspace-clientrs/
├── Cargo.toml                 # [workspace] — dépendances unifiées via [workspace.dependencies]
├── crates/
│   ├── protocol/              # Types du protocole Backspace, sérialisation serde/protobuf,
│   │                          #   validation des messages — SANS I/O, testable unitairement
│   ├── core/                  # Logique métier : sessions, auth, reconnexion, cache messages,
│   │                          #   machine d'état de connexion — async Tokio, pas de UI ni de réseau direct
│   ├── transport/             # reqwest + tokio-tungstenite + client LiveKit (livekit 0.13),
│   │                          #   backoff/reconnexion, token refresh
│   ├── media/                 # Capture (livekit capturer / xcap), audio (cpal), APM,
│   │                          #   pipeline voix/vidéo/screen — wraps autour du SDK LiveKit
│   ├── secrets/               # keyring-core + stores natifs, fallback chiffré
│   ├── ui/                    # Iced 0.14 : vues, messages, animations — dépend de core/protocol,
│   │                          #   jamais de transport/media directement (via ports/traits)
│   └── app/                   # Binary : orchestration, config, packaging hooks
├── dist.toml                  # cargo-dist
└── .cargo/config.toml         # rustflags exigés par livekit-rust-sdks
```

Principes : dépendances en sens unique (ui → core ← transport/media), `protocol` sans I/O pour le tester, `media` isolé car c'est le crate au build le plus lourd (libwebrtc) — un échec de build LiveKit ne bloque pas le reste.

---

## Risques identifiés

1. **0.x partout** : iced, egui, reqwest, livekit, xcap sont en 0.x — breaks entre mineures possibles. Mitigation : pinner les versions exactes, lire les CHANGELOG, CI de compilation sur chaque bump.
2. **Build LiveKit lourd** : libwebrtc/webrtc-sys 0.4.0 — temps de build et rustflags spécifiques ; CI à budgéter (builds.yml du repo rust-sdks comme référence).
3. **Wayland** : aucune crate de capture ne couvre fiably Wayland (xcap ⛔, scap non maintenu). Mitigation : portail XDG desktop portal / PipeWire dédié + message d'erreur explicite sur sessions non supportées.
4. **Licence Slint** : si Slint était retenu, la licence (GPLv3/royalty-free/commerciale) doit être tranchée avant tout développement.
5. **Accessibilité Iced** : issue ouverte depuis ~4,5 ans (survey 2025) ; à réévaluer avant ship si l'accessibilité est un requirement.
6. **webrtc-rs interop navigateur** : pas de CI interop navigateur ; si Backspace doit dialoguer avec des clients web/junior, préférer le SDK LiveKit (interop prouvée en production LiveKit).
7. **Auto-update maison** : pas de plugin officiel hors Tauri ; le module updater (signatures, rollback) est du travail non trivial à planifier.

---

## Sources

- https://crates.io/api/v1/crates/{iced,egui,eframe,livekit,tokio,reqwest,tokio-tungstenite,keyring-core,cargo-dist,slint,rodio,cpal,str0m} (versions vérifiées le 16/12/2026)
- https://github.com/iced-rs/iced/releases/tag/0.14.0 (release 0.14.0)
- https://www.phoronix.com/news/Iced-0.14-Rust-GUI-LIbrary (usage COSMIC)
- https://www.pistack.xyz/posts/2026-12-10-rust-gui-frameworks-egui-iced-slint-comparison/ (comparaison déc. 2026 : licences, stars, rendering, accessibilité)
- https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html (survey IME/accessibilité)
- https://blog.zortax.de/posts/benchmarking-gui-frameworks (benchmarks RAM/CPU Iced vs egui)
- https://ruststudio.org/rust-gui-framework-comparison (tableau six frameworks, nov. 2026)
- https://github.com/livekit/rust-sdks (README : plateformes, features, « Tokio is required »)
- https://github.com/livekit/rust-sdks/blob/main/livekit/CHANGELOG.md et /libwebrtc/CHANGELOG.md (versions 0.13.0, APM, desktop capturer)
- https://webrtc.rs/blog/2026/09/19/announcing-webrtc-v0.21.0.html et /blog/2026/08/01/the-path-to-webrtc-1.0 (état webrtc-rs, gaps)
- https://github.com/webrtc-rs/webrtc/releases (v0.21.4, 14 déc. 2026)
- https://crates.io/crates/str0m (0.26.0, statut SFU)
- https://docs.rs/crate/keyring/latest et https://github.com/open-source-cooperative/keyring-rs/wiki/Keyring-Crate (architecture keyring-core v5)
- https://docs.rs/crate/xcap/latest/source/README.md (matrice de support, Wayland ⛔)
- https://github.com/zed-industries/scap ; https://rustio.net/crate/scrap (état scrap/scap) ; https://dev.to/agasta/i-needed-cross-platform-screen-capture-in-rust-so-i-built-pinray-4gi
- https://crates.io/crates/cpal et https://crates.io/crates/rodio (0.18.2 / 0.23.0)
- https://tauri.app/blog/tauri-2.13/ ; https://v2.tauri.app/plugin/updater/ ; https://v2.tauri.app/release/updater/ (Tauri 2.13, updater)
- https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12 ; https://dioxuslabs.com/blog/release-070
- https://github.com/axodotdev/cargo-dist (0.34.0) ; https://skills.rest/skill/release-packaging-sixdd6 (limites AppImage) ; https://docs.crabnebula.dev/packager/
- https://github.com/rustdesk/rustdesk/issues/17162 (migration RustDesk vers ScreenCaptureKit)

---

**Recommandation finale : Iced 0.14 + Tokio 1.54 + reqwest 0.13 (rustls) + tokio-tungstenite 0.30 + SDK LiveKit `livekit` 0.13 + keyring-core 1.1 + cargo-dist 0.34, workspace 7 crates comme section 9. Repli GUI : egui/eframe 0.38.**

VERDICT: COMPLETE
