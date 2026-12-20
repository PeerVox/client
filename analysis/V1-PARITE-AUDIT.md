# V1 — Audit de parité fonctionnelle (frontend 1.13.0 synchronisé, shell Tauri 2)

Date : 19/12/2026. Périmètre : `frontend/` ; lecture de `src-tauri/` autorisée pour les preuves, **aucune modification** (`src-tauri/`, `.gitea/` : Codex). Non commité (OpenCode).

**Règle de lecture.** « Implémenté » = code présent **et** couvert par des tests jsdom ; cela ne vaut **pas** validation sur WebView2/WebKit (aucune machine réelle disponible ici, aucun test d'exécution). Les points qui exigent un test réel sont marqués ⚠ RÉEL.
Le frontend est le client web upstream 1.13.0 ; les domaines « serveur, salons, DM, rôles, réactions, pièces jointes » sont donc **hérités à l'identique** (3547 tests de la suite) et seule leur adaptation à Tauri (routage d'instance, bridge, CSP) est auditée.

## 0. Synthèse

| Domaine | État | Prio du risque restant |
|---|---|---|
| Auth / instances | Implémenté (partiel : jeton en `localStorage`) | P1 |
| Serveurs / salons texte | Implémenté (hérité) | P2 |
| **Salons vocaux** | Implémenté ; cause de la déconnexion immédiate **non établie** (diagnostic rendu visible) | **P0** ⚠ RÉEL |
| DM / groupes / **appel privé** | Implémenté (hérité) ; ⚠ RÉEL non testé | **P0** |
| Permissions / rôles / admin | Implémenté (hérité) | P2 |
| Réactions / pièces jointes | Implémenté (hérité) ; liens externes à vérifier | P1 |
| **Notifications** | **Partiel** (natives en premier plan/arrière-plan fenêtre ; pas de push mobile/hors-ligne) | **P0/P1** |
| Audio/vidéo/partage d'écran | Partiel (dépend de WebView2/WebKit non testées) | **P0** ⚠ RÉEL |
| Raccourcis / **PTT** | **Partiel** : locaux à la fenêtre uniquement | **P0** (PTT) |
| Fenêtres natives | Implémenté (décorations natives, mémorisation) | P2 |
| Paramètres / persistance | Implémenté (hérité, `localStorage`) ; session non en trousseau | P1 |

## 1. P0 vocal

**1.1 Flux d'entrée.** `joinVoiceChannel` (`utils/voice.ts:197`) → `useLiveKit.connect` (`hooks/useLiveKit.ts:756`) → `POST /api/livekit/token` (`useLiveKit.ts:842`) → `room.connect` → WS `voice_join`. Identique à l'upstream (diff vérifié, cf. `V1-VOICE-BUG.md`). Défaut d'origine : échec **muet** ; corrigé (toast + log par étape, `useLiveKit.ts` ~1183-1195, 2 tests). **Cause de la sortie immédiate : non établie** ; hypothèses classées dans `V1-VOICE-BUG.md` (H1 CSP `ws:` = `tauri.conf.json` `connect-src` sans `ws:`/`http:` ; H2 `LIVEKIT_URL` vide/503 ; H3 403). Procédure de preuve : `V1-VOICE-TEST-PLAN.md`. Statut : **partiel, bloquant tant que non tranché** (⚠ RÉEL, comptes valides requis).

**1.2 Permissions micro/caméra.** Pré-armement du micro dans le geste (`voice.ts:132`) ; refus → mode auditeur sans déconnexion (`useLiveKit.ts` ~540-575). **Côté Rust : aucun gestionnaire de permission WebView** (`grep permission src-tauri/src` : seulement `my_permissions` du modèle). Le comportement de l'invite WebView2 (par défaut) / WebKitGTK (`enable-media-stream`) / WKWebView (`Info.plist`) est donc **non vérifié** — ⚠ RÉEL, **à transmettre à Codex** (déjà noté M1-MEDIA-FIXES §4 ; bundling : `NSMicrophoneUsageDescription`, entitlements, M5-GRAPH-COMPAT).

**1.3 Appel privé.** Jeton DM via `livekit.dmToken` (`useLiveKit.ts:842`) ou identifiants portés par la sonnerie (fédéré) ; sonnerie et notifications d'appel via `AudioManager`/alertes. Hérité, testé en jsdom ; ⚠ RÉEL non testé. Sur macOS, sonnerie OGG potentiellement muette (M5-GRAPH-COMPAT).

**1.4 PTT.** Raccourcis **locaux** via `setupWebFallback` (`hooks/useKeybinds.ts:255`) : le PTT marche **fenêtre au premier plan** ; `syncKeybinds` renvoie `false` (`tauriBridge.ts:79`) donc **aucun raccourci global** (partiel, limite connue). **Défaut d'information corrigé** : sous Tauri `isElectron()` est vrai, donc le panneau Raccourcis masquait la note « fonctionne uniquement fenêtre active » et laissait croire à un PTT global. Ajout de `keybinds.note.tauriLocalOnly` (5 locales) + note dans `KeybindsPanel.tsx` si `isTauriShell()`, 2 tests. Pour un PTT global : hook OS côté Rust (Windows/macOS/Linux X11/portail Wayland) — **proposition à Codex**, non trivial.

**1.5 Périphériques.** Énumération/sélection hérités (`useAudioDevices`, `AudioInputSection`) ; libellés vides tant qu'aucun `getUserMedia` réussi (standard) ; `setSinkId` absent sous WebKit géré (`AudioOutputSection.tsx:23`). ⚠ RÉEL.

**1.6 Partage d'écran.** Sous Tauri : `getDisplayMedia` de la WebView (`ScreenShareSetup.tsx:86`, branche `electron = isElectron() && !isTauriShell()`), pas de sélecteur de sources maison ; audio système par défaut `true` seulement sous Windows (`platform.ts: defaultShareAudio`). Disponibilité réelle : WebView2 supposée, WebKitGTK/WKWebView limités — ⚠ RÉEL.

## 2. P0/P1 notifications

| Élément | Constat (preuve) | État |
|---|---|---|
| Envoi OS | `tauriBridge.ts:34` → commande Rust `send_notification` (plugin notification), repli `new Notification` | Implémenté ; ⚠ RÉEL |
| Réglage appareil | `desktopNotificationStore.ts` : `readPermission()` renvoie `'granted'` dès `isElectron()` (donc sous Tauri) — **aucune vérification de la permission OS** (Android 13+/macOS/iOS l'exigent) | Partiel |
| Contrôleur | `NotificationController.tsx:181` : suivi du focus via `window.backspace.onWindowFocusChange` → `getCurrentWindow().onFocusChanged` (`tauriBridge.ts:55`). **Corrigé** : rejet de promesse non géré (capability manquante) ignoré, `.catch` ajouté (échec = notifications sans filtre de focus) | Implémenté |
| Clic sur notification | **absent** : le bridge n'a pas `onNotificationClick` (`notifications.ts:11` ne reçoit rien) : taper la notification n'ouvre pas le salon | Absent — **à Codex** (événement de clic du plugin) |
| Web Push / `push-sw.js` | `PushController.tsx:76` et `webPush.ts:51` : inactifs si `isElectron()` → **jamais enregistrés sous Tauri** (aucun service worker push). Pas de FCM/APNs → **aucune notification hors fenêtre ouverte/processus vivant** | Absent par conception (P1 ; décision produit) |
| Badge | `setBadgeCount: () => {}` (`tauriBridge.ts:39`) | Absent (P2) |
| SW PWA (`SwAutoUpdate`) | enregistrement `/sw.js` non gardé sous Tauri (`SwUpdatePrompt.tsx:1`) : comportement du service worker sous protocole Tauri non vérifié | ⚠ RÉEL (P1) |

## 3. Autres domaines

**Auth / instances.** Sélecteur d'instance au premier lancement (`InstancePicker.tsx`, i18n 5 locales), réécriture `/api|/uploads|/ws` vers l'instance (`platform/instanceRouting.ts`), `getInstanceUrl/clearInstanceUrl` (`tauriBridge.ts:65-71`), multi-instances héritées. **Écart** : le jeton de session est en `localStorage` (`stores/authStore.ts:213`) ; les commandes Rust (`nativeApi`, trousseau) **ne sont utilisées par aucun composant** (`grep nativeApi` hors bridge/tests : aucun) → stockage en clair dans le profil WebView, contrairement à l'intention M0 (P1, sécurité : décision humaine). CSP `connect-src` autorise `https:`/`wss:` seulement : une instance en `http://` est bloquée (documenté dans l'écran).

**Serveurs, salons, DM/groupes, rôles/permissions/admin.** Code upstream inchangé par le portage ; tests hérités verts (suite 351 fichiers). Spécifique 1.13 : épingles DM et compteurs de mentions (`dmSidebarPinStore`, `unreadCountStore`) — l'instance de test 1.12 répond 404 aux épingles (toléré).

**Réactions, pièces jointes.** Upload tus (`utils/tusUrl.ts` ; XHR réécrit par `instanceRouting`), téléchargements/copie d'image (`utils/imageActions.ts`, blob via `fetch` ; CSP `connect-src blob: data:` présent). **Liens externes** : 16 `target="_blank"` et 4 `window.open` dans le frontend ; **aucun plugin d'ouverture ni gestionnaire de nouvelle fenêtre côté Rust** (`grep opener|on_new_window|shell src-tauri` : vide). Le comportement des liens externes sous Tauri 2 (ignorés ou ouverts dans la WebView ?) est **non vérifié** — ⚠ RÉEL, **P1, à transmettre à Codex** : plugin d'ouverture limité à `https:`.

**Fenêtres natives.** Décorations natives, barre custom désactivée (`platform.ts`), F11 (`useFullscreenShortcut.ts`), mémorisation taille/position (Rust). Implémenté ; ⚠ RÉEL.

**Paramètres / persistance.** Stores zustand persistés en `localStorage` (par origine `tauri://localhost`/`http://tauri.localhost` : **un changement d'origine de la WebView (schéma, mise à jour de l'identifiant) perdrait les réglages et la session** — risque à garder en tête pour `useHttpsScheme`/identifiant d'app, côté Rust). Mises à jour : `getUpdateStatus` → capacité `external` (`tauriBridge.ts:46`), pas d'updater (M5).

## 4. Correctifs appliqués dans cette tâche (triviaux, testés)
1. `KeybindsPanel.tsx` + 5 `settings.json` : note « raccourcis locaux uniquement » sous Tauri ; `KeybindsPanel.test.tsx` +2.
2. `tauriBridge.ts:55` : `onFocusChanged` protégé par `.catch` (pas de rejet non géré).
(Déjà livrés avant : toast d'échec vocal, i18n `InstancePicker`, masquage des liens de releases amont, F11.)

## 5. À proposer à Codex (hors périmètre frontend)
| # | Demande | Prio |
|---|---|---|
| C1 | Gestionnaire de permissions WebView (micro/caméra/capture) + `Info.plist`/entitlements ; vérifier `ws:` dans `connect-src` selon l'URL LiveKit (preuve d'abord) | **P0** |
| C2 | Événement de clic de notification → `onNotificationClick` du bridge (ouvrir le salon) ; permission notifications Android/iOS/macOS | P0/P1 |
| C3 | Plugin d'ouverture de liens externes (`https:` seulement) + capability | P1 |
| C4 | PTT/raccourcis globaux (hook OS) ou assumer « local à la fenêtre » | P1 |
| C5 | Stockage du jeton en trousseau (commandes déjà présentes) ou assumer `localStorage` | P1 |
| C6 | Badge, autostart, updater | P2 |

## 6. Limites
Aucun test d'exécution réel ; aucun résultat vocal réel (identifiants de test invalides) ; l'état « implémenté » des domaines hérités repose sur la suite upstream en jsdom ; les points ⚠ RÉEL sont à confirmer sur Windows (puis Linux/macOS).

Résultats de cette passe : `tsc --noEmit` OK ; `vitest run` 351 fichiers passés / 351, 3549 tests passés, 1 todo (`connect-src ws:`) ; `pnpm build` code 0.

Vérifiez les références de code avant de vous y appuyer.
