# M5 — Compatibilité graphique et intégration bureau (Linux / macOS)

Date : 19/12/2026. Spec : `analysis/M5-DISTRIBUTION-MATRIX.md`. Périmètre : `frontend/` (lecture + correctifs triviaux) ; `src-tauri/` non modifié.
**Limite générale : aucun test sur WebKitGTK ni WKWebView réels.** Tout ci-dessous est de la lecture statique ou des tests jsdom ; aucun comportement plateforme n'est déclaré valide.

## 1. Audit graphique

### Linux (WebKitGTK)
| Prio | Écart / point | Preuve | Statut |
|---|---|---|---|
| P1 | **Service worker PWA enregistré sans garde Tauri** : `SwAutoUpdate` utilise `useRegisterSW` (`components/ui/SwUpdatePrompt.tsx:1`), monté inconditionnellement dans `App.tsx` (`<SwAutoUpdate />`). Le comportement des service workers sur le protocole personnalisé Tauri (WebKitGTK/WKWebView) n'est pas vérifié ; un échec d'enregistrement ou un cache SW qui masque les assets embarqués serait gênant. | grep `virtual:pwa-register`, `serviceWorker` | **À valider sur machine**, pas corrigé (changement de comportement non testable ici). Piste : ne pas monter `SwAutoUpdate` si `isTauriShell()`. |
| P1 | **Dépendances système média** : sons `.ogg` (`audio/AudioManager.ts:179`), H264/HEVC, `getUserMedia`/`getDisplayMedia` passent par GStreamer / PipeWire sous WebKitGTK ; paquets non déclarés (voir §2). | `AudioManager.ts:179` ; M1-MEDIA-FIXES §4 | À déclarer côté packaging ; validation machine. |
| P2 | Décorations natives : fenêtre `decorations: true` (`tauri.conf.json`) ; la barre custom est désactivée (`platform.ts: CUSTOM_TITLE_BAR_ENABLED=false`) → aucun doublon attendu. Rendu GTK (CSD/SSD selon GNOME/KDE/Wayland) non vérifié. | `titleBarMode.test.ts` (jsdom) | Non vérifié réel. |
| P2 | **Polices** : DM Sans et Inter embarquées en woff2 (`styles/globals.css:1-30`, `public/fonts/`) → pas de dépendance aux polices système sous Linux ; `font-src 'self' data:` autorise. Repli `-apple-system, BlinkMacSystemFont, system-ui, sans-serif` (`globals.css:121`) correct. Rendu réel non vérifié. | lecture | Pas d'écart repéré. |
| P2 | Flou verre : `backdrop-filter` avec préfixe `-webkit-` (`globals.css:205-219`), 21 composants utilisent `glass-*`/`backdrop-blur`. WebKitGTK peut désactiver l'accélération (rendu logiciel) → flous coûteux/ignorés selon la configuration ; non mesuré. | grep | Non vérifié. |
| P2 | Barres de défilement `::-webkit-scrollbar` (`globals.css:157-177`, `:419-427`) : supportées par WebKit ; pas de repli `scrollbar-width`. Pas d'écart. | lecture | OK en principe, non vérifié. |
| P3 | Fonctions JS récentes : seulement 4 occurrences de `toSorted/structuredClone/at(-1)/lookbehind` hors tests (aucun lookbehind). Version minimale de WebKitGTK à fixer côté packaging (`libwebkit2gtk-4.1`). | grep | Faible risque. |
| P3 | Layout Mobile vs Desktop : bascule par largeur (`interfaceScale.ts:20-24`, < 600 px ou < 768 px logiques). Fenêtre desktop min 720 px (`tauri.conf.json`) < 768 : **entre 720 et 767 px, le layout mobile s'affiche sur desktop**, sans contrôles de fenêtre custom (ok avec décorations natives) mais avec navigation mobile. Comportement upstream hérité ; à décider : `minWidth` ≥ 768 (src-tauri) ou accepter. | `interfaceScale.ts:15-24`, `tauri.conf.json` | **À transmettre à Codex** (`minWidth: 768`) ; décision produit. |
| P3 | CSP : `frame-src https:`, `connect-src … blob: data:`, `worker-src 'self' blob:`, `media-src … blob: data:` présents (`tauri.conf.json`), `tauriCsp.test.ts` les vérifie statiquement. Application effective par WebKit non testée. `http://` d'instance bloqué par CSP (documenté dans `InstancePicker`). | `tauriCsp.test.ts` | Statique seulement. |

### macOS (WKWebView)
| Prio | Écart / point | Preuve | Statut |
|---|---|---|---|
| P1 | **Sons d'interface muets si l'OGG n'est pas décodé** : `AudioManager.ts:179-187` charge `/sounds/<nom>.ogg` ; en cas d'échec le son est mémorisé dans `failedSounds` (`:26,174,187`) → silencieux, **mais un `console.error` est émis une fois par son**. Le support Ogg de `decodeAudioData` dans WKWebView n'est pas vérifié (dépend de la version de macOS). Solution robuste : fournir aussi `.m4a`/`.mp3` (assets, décision) puis tenter dans l'ordre. | lecture | Non corrigé (nécessite de nouveaux assets audio). |
| P1 | **`getDisplayMedia` limité** : `ScreenShareSetup.tsx:84` suppose l'appel natif de la WebView ; pas de sélecteur de sources en Tauri. `defaultShareAudio()` → `false` hors Windows (`platform.ts`). Disponibilité réelle sous WKWebView et permission d'enregistrement d'écran macOS : non vérifiées. | M1-MEDIA-FIXES §4 | Validation machine. |
| P2 | `setSinkId` absent sur Safari/WebKit : l'UI le gère déjà (`AudioOutputSection.tsx:23-30`, `AppLayout.tsx:193`) en masquant le sélecteur de sortie. | lecture | OK d'après le code. |
| P2 | Décorations natives macOS : mode `none` testé (`titleBarMode.test.ts`) ; feux tricolores natifs. Aucun inset (`--titlebar-inset: 0`) → pas de chevauchement attendu. Non vérifié réel. | test jsdom | Non vérifié réel. |
| P3 | Raccourcis claviers : libellés Cmd/Option via `isElectronMac()` (`KeybindsPanel.tsx:38-39`) ; les raccourcis globaux n'existent pas en Tauri (`syncKeybinds → false`). | lecture | Info. |

## 2. Intégration bureau : ce que le bundling Tauri attend (à transmettre à Codex)

Clés vérifiées dans le code source de `tauri-utils 2.11.1` (`src/config.rs`, registre cargo local) : `BundleConfig` expose `active, targets, createUpdaterArtifacts, publisher, homepage, icon, resources, copyright, license, licenseFile, category, fileAssociations, shortDescription, longDescription, useLocalToolsDir, externalBin, windows, linux, macOS, iOS, android`. Le comportement exact du bundler (erreur ou avertissement si une icône manque) **n'a pas été exécuté** : à confirmer au premier `cargo tauri build`.

État actuel (`src-tauri/tauri.conf.json`) : `bundle.active=true`, `targets="all"`, `category="SocialNetworking"` ; **aucune clé `icon`** (la valeur par défaut de `icon` est un `Vec` vide) ; `version` = `0.1.0` ; icônes présentes : `icons/icon.ico` et `icons/icon.png` (512×512 RGBA) uniquement ; pas de `Info.plist`, ni d'entitlements, ni de description.

À fournir côté `src-tauri/` :

| Cible | Clé / fichier | Contenu attendu |
|---|---|---|
| Toutes | `bundle.icon` | liste explicite, p. ex. `icons/32x32.png`, `icons/128x128.png`, `icons/128x128@2x.png`, `icons/icon.icns`, `icons/icon.ico` (jeu produit par `cargo tauri icon icons/icon.png` à partir du PNG 512 ; icône source à valider par un humain) |
| Toutes | `version` | passer de `0.1.0` à la version de release (`1.0.0-rc.N`, cohérent avec `Cargo.toml` ; checklist V1 déjà notée) |
| Toutes | `bundle.publisher`, `shortDescription`, `longDescription`, `copyright`, `license`/`licenseFile`, `homepage` | métadonnées affichées par DEB/RPM/NSIS (valeurs à fournir par le propriétaire) |
| Linux DEB | `bundle.linux.deb.depends` / `recommends` / `section` / `priority` / `desktopTemplate` | dépendances à déclarer : `libwebkit2gtk-4.1-0`, `libgtk-3-0`, `libayatana-appindicator3-1` (si tray), GStreamer pour le média (`gstreamer1.0-plugins-good`, `-bad`, `-libav` en `recommends`), PipeWire/portail pour le partage d'écran en `recommends`. Noms de paquets Debian cités de mémoire : **à vérifier** sur Debian/Ubuntu cibles |
| Linux RPM | `bundle.linux.rpm.depends` / `recommends` | équivalents Fedora (`webkit2gtk4.1`, `gtk3`, `gstreamer1-plugins-good`…) : **à vérifier** |
| Linux AppImage | `bundle.linux.appimage.bundleMediaFramework` | `true` pour embarquer GStreamer (sons OGG, H264) — augmente la taille ; `files` pour fichiers supplémentaires |
| Linux `.desktop` | généré par le bundler (modèle personnalisable via `desktopTemplate`) | `Name`, `Categories` (dérivées de `category`), `Icon`, `StartupWMClass` : vérifier après build que `StartupWMClass` correspond au `WM_CLASS` réel de la fenêtre (non vérifié) |
| macOS | `bundle.macOS.infoPlist` (ou `src-tauri/Info.plist`, lu automatiquement s'il est à côté de la config) | `NSMicrophoneUsageDescription`, `NSCameraUsageDescription` (sans elles, `getUserMedia` échoue/crashe) ; texte à rédiger |
| macOS | `bundle.macOS.entitlements` | `com.apple.security.device.audio-input`, `com.apple.security.device.camera` (runtime durci) ; réseau client si sandbox |
| macOS | `bundle.macOS.minimumSystemVersion`, `signingIdentity`, `hardenedRuntime`, `dmg` | décision utilisateur (certificats) ; macOS non bloquant selon la spec |
| Windows NSIS | `bundle.windows.nsis` (`installMode`, icône d'installateur) | à régler avec Codex |
| Fenêtre | `app.windows[0].minWidth` | 720 aujourd'hui ; 768 évite le layout mobile en fenêtre desktop (voir §1, P3) |

## 3. Correctifs frontend appliqués (triviaux, vérifiables vitest)

- **M3-3 (cibles tactiles)** : les boutons d'icône des en-têtes mobiles passent de `w-8 h-8` à `w-11 h-11 -mx-1.5` (44 px de zone tactile, largeur de mise en page inchangée : 44 − 12 = 32). Même motif que celui déjà utilisé upstream (`MobileChatScreen.tsx:133`). Fichiers : `MobileScreenHeader.tsx`, `MobileChatScreen.tsx` (2), `MobileYouScreen.tsx`, `MobileSpacesScreen.tsx` (2), `MobileVoiceFullScreen.tsx` (2). Test ajouté dans `MobileScreenHeader.test.tsx`. Hauteur 44 < 48 (`h-12`) : pas de débordement attendu, **rendu non vérifié visuellement**.
- Non appliqués : boutons `w-6 h-6` (`MobileFolderSheet`, `MobileGroupDmInfo.tsx:452`, `MobileVoiceFullScreen.tsx:487`, positionnés en absolu : risque de chevauchement), puces rondes de `MobileVoiceMiniBar` (apparence).
- **M3-2 (zone sûre haute)** : **non appliqué** — non testable en jsdom (`env()`), risque de régression sur toute la pile d'écrans.
- Déjà fait (M3) : `InstancePicker` (zones sûres, pas d'autofocus mobile, `autoCapitalize/autoCorrect`).

## 4. Tests
`tsc --noEmit` OK ; `vitest run` complet : 337 fichiers, 3411 tests passés, 2 todo.

## 5. Ce qui n'est PAS établi
Rendu réel sous WebKitGTK/WKWebView, décodage OGG, `getDisplayMedia`, service workers sous protocole Tauri, flous/accélération, `.desktop`/`StartupWMClass`, noms exacts de paquets de dépendances, comportement du bundler sans `bundle.icon`.

Vérifiez les références de code avant de vous y appuyer.
