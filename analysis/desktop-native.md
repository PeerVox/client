# Client desktop Electron — cartographie du code natif

> **Direction mise à jour :** cette cartographie reste la référence des comportements Electron à porter, mais sa recommandation historique Iced est remplacée par la migration Tauri 2 et la réutilisation du frontend React upstream. Voir [ADR-0007](../docs/adr/0007-tauri2-et-reutilisation-frontend.md) et [l'audit M0 Tauri 2](m0-tauri2-audit.md). Ne pas traiter les équivalences crate/plugins ci-dessous comme validées sans vérification de la matrice plateforme.

Source analysée : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Portée : `packages/desktop/src` (~6 836 lignes TS) + docs système `desktop.md`, `desktop-security.md`.
Objectif : réimplémentation Rust native — ce document décrit ce que le shell natif Electron apporte et ce qu'un client Rust doit reproduquer.

## 1. Architecture générale

- **Electron 39.2.5** (épinglé), shell unique : `main.ts` (1 546 lignes) = process principal ; `preload.ts` (183 lignes) = pont IPC ; renderer = client web servi par `loadURL`/`loadFile`.
- Le renderer charge **l'application web** (même bundle que `packages/web`) — le desktop est un shell durci, pas une UI distincte. Conséquence Rust : l'équivalent est un WebView (Tauri) OU un rendu natif (Iced/egui) ; la logique natif ci-dessous (tray, deep links, keybinds, mises à jour) reste à porter.
- `packages/desktop/src` fichiers : main.ts, preload.ts, windowState.ts, windowOpenPolicy.ts, navigationPolicy.ts, screenSharePolicy.ts, updateCapability.ts, deepLinkPolicy.ts, instancePersistence.ts, trayState.ts, trayIcon.ts, appLaunch.ts, autoStart.ts, keybindManager.ts, nativeWindowKeybinds.ts, activity.ts, notificationPolicy.ts, notificationBody.ts, notifications.ts, recovery.ts, recoveryPolicy.ts, updater.ts, ipc/*.

## 2. Persistance instance (instancePersistence.ts)

- Fichier `<userData>/backspace-instance.txt` : URL de l'instance épinglée (ou `file://` pour le picker local). Écriture **atomique** (tmp + rename) via `writeTextFileAtomic` (ipc/atomicFile.ts).
- `loadPersistedInstanceUrl()` lit au démarrage ; `BACKSPACE_URL` env var a la priorité (documenté, utilisé par les tests et le dev).
- IPC : `get-instance-url`, `set-instance-url` (charge l'URL ou repli sur le picker), `clear-instance-url` (repli picker `file://`).
- **Rust** : équivalent trivial — fichier de config local avec écriture atomique ; la notion « instance épinglée » doit être conservée (multi-instances possible via le picker).

## 3. Cycle de vie fenêtre (windowState.ts, main.ts)

- **État unique** `WindowState = 'ready' | 'visible' | 'closing'` (windowState.ts:7) — remplace les booléens `isReady`/`isQuitting`.
- **Quitter = toujours cacher** (`requestClose` → `event.preventDefault()` + `hide()`), jamais quitter. La fermeture réelle passe par `attemptAppQuit(reason)` : garde anti-double-déclenchement `isQuitting`, puis `window.close()` → `app.quit()`.
- `isAppQuitting()` = verrou process-wide pour les callbacks asynchrones (tray, notifications, IPC).
- **Fenêtre cache** : `showWindow()`/`hideWindow()` gèrent la recréation après fermeture réelle ; `ready-to-show` pilote le premier affichage.
- `isMainWindowFocused()` = focus du focusable actif (fenêtre ou child overlay screen-share).

## 4. Tray (trayState.ts, trayIcon.ts)

- Tray system avec menu : show/hide window, quit, actions instance. État tray géré par `trayState.ts` ; icône contextuelle (`trayIcon.ts`).
- IPC : `set-app-menu-visibility` (toggle tray), `show-notification` (notification tray + badge).
- **Rust** : tray natif via `tray-icon` crate (Windows/macOS/Linux) — standard.

## 5. Deep links (deepLinkPolicy.ts, appLaunch.ts)

- Schéma `backspace://` enregistré (electron-builder.yml `protocols`).
- `isBackspaceDeepLink(url)` : valide schéma + host `join` + paramètre `instance`.
- `parseJoinDeepLink(url)` : extrait l'instance ; `getDeepLinkTarget(raw)` : cible de join.
- `launchWithDeepLink(raw)` au démarrage + gestion `open-url` (macOS) / seconde instance.
- **Rust** : protocole custom via registre OS (Windows/macOS) — à implémenter (crate `open` ou registre manuel + single-instance plugin).

## 6. Auto-start (autoStart.ts)

- Lancement système : `setLoginItemSettings` Electron (Windows registry / macOS LaunchAgents / Linux XDG autostart).
- IPC : `set-auto-launch`, `get-auto-launch`.
- **Rust** : crate `auto-launch` ou implémentation manuelle par plateforme.

## 7. Raccourcis clavier globaux (keybindManager.ts, nativeWindowKeybinds.ts)

- **uiohook-napi** (module natif, `npmRebuild: false`, binaire prébuildé) pour les keybinds globaux (fonctionne même quand l'app n'a pas le focus).
- `nativeWindowKeybinds.ts` : keybinds fenêtre (show/hide, quit) — enregistrés au démarrage, désactivés pendant la suppression d'account (policy), restaurés à la fin.
- **Rust** : crate `global-hotkey` (Windows/macOS) ou X11/Wayland specifics sur Linux. Point d'attention Linux (Wayland ne supporte pas les global shortcuts de la même façon).

;## 8. Activité / présence (activity.ts)

- `computeActivityState()` : dérive l'état d'activité (actif/inactif) depuis les événements fenêtre/input.
- IPC : `set-activity-state` (sync renderer↔main), `get-activity-state`.
- **Rust** : logique pure à porter (state machine simple).

## 9. Notifications (notifications.ts, notificationPolicy.ts, notificationBody.ts)

- `show-notification` IPC → notification native + badge tray. `notificationPolicy.ts` décide quoi afficher ; `notificationBody.ts` construit le corps (anti-doublons, contexte).
- **Rust** : crate `notify-rust` (dbus/Windows notifications).

## 10. Recovery (recovery.ts, recoveryPolicy.ts)

- `isAccountRemovalRecoveryUrl(url)` : URL de recovery après suppression de compte ; `getAccountRemovalRecoveryTarget`.
- **Rust** : logique à porter + deep-link handler associé.

## 11. Mises à jour (updater.ts, updateCapability.ts)

- `electron-updater` (provider GitHub), `initAutoUpdater()` inconditionnel : premier check 10 s après lancement, puis toutes les 4 h.
- **Capability probe** (`updateCapability.ts`) : `codesign -d -r-` sur le bundle macOS → classe `manual` (cdhash ad-hoc, pas de team id → update impossible) vs `auto` (certificat). En `manual` : `autoDownload` OFF (évite 228 MB téléchargés inutilement), pas de bouton Restart, message explicite.
- IPC : `check-for-updates`, `install-update`, `get-auto-update-capability`.
- **Rust** : stratégie d'update à redéfinir (signatures + canal). Point critique : sans signature vérifiable, pas d'auto-update fiable — le client Rust doit gérer la vérification de signature (ou documenter le gap comme l'upstream).

## 12. Registre IPC complet (preload.ts → ipc/)

| Canal | Direction | Handler |
|---|---|---|
| get-instance-url / set-instance-url / clear-instance-url | invoke | instancePersistence + loadURL/loadFile |
| set-app-menu-visibility | send | tray |
| show-notification | send | notifications |
| set-activity-state / get-activity-state | send/invoke | activity |
| check-for-updates / install-update / get-auto-update-capability | invoke | updater |
| set-auto-launch / get-auto-launch | invoke | autoStart |
| get-screen-sources / get-screen-share-picker-mode | invoke | screenSharePolicy (gardes : sender=main window, focus, cache 1 s) |
| set-connected-origins | send | navigationPolicy (allowlist fédération) |

**Surface preload (`window.backspace`)** : getPlatform, getVersions, getBaseUrl, getInstanceUrl, setInstanceUrl, clearInstanceUrl, getAppVersion, setAppMenuVisibility, showNotification, setActivityState, getActivityState, onActivityStateChanged, getAutoUpdateCapability, onUpdateStateChanged, onUpdateAvailable, onUpdateNotAvailable, onUpdateError, onUpdateDownloadProgress, onUpdateDownloaded, checkForUpdates, installUpdate, setAutoLaunch, getAutoLaunch, onAutoLaunchChanged, getScreenSources, getScreenSharePickerMode, onScreenSourcesChanged, setConnectedOrigins, onDeepLink, onAccountRemovalRecovery.

**Rust** : ce registre devient l'API interne du core ↔ UI. En Tauri : commandes + events. En Iced/egui : messages/msg subscription.

## 13. Sécurité durcie (desktop-security.md) — à conserver en Rust

- **webPreferences** : `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`. Le renderer est **non fiable** (charge du code web distant/fédéré). En Rust : si WebView (Tauri), conserver l'isolation ; si rendu natif, le « renderer non fiable » disparaît mais les contenus distants (embeds, fédération) restent à sand-boxer.
- **Fuses Electron** (RunAsNode off, EnableNodeCliInspectArguments off, OnlyLoadAppFromAsar on) via `@electron/fuses` dans `afterPack.js` — spécifique Electron, non applicable en Rust (équivalent : durcissement binaire natif, pas de REPL/node embed).
- **will-navigate deny** (`navigationPolicy.ts`, testé unitairement) : allowlist = même origine + picker file:// exact + origines fédération connues. Defense-in-depth contre détournement du frame top-level. **Rust** : équivalent à porter dans la logique de navigation (si WebView) ou rendre obsolète (rendu natif).
- **Screen-source enumeration gated** (`screenSharePolicy.ts`) : sender = main window + fenêtre focus + cache 1 s. Contre la collecte silencieuse par un renderer hostile. **Rust** : garder le gate si capture d'écran exposée à du code distant.
- **Asar integrity NON activée** (gap documenté, gated sur Developer ID). **Signing** : macOS ad-hoc seulement, Windows/Linux unsigned — gap connu (voir desktop-packaging.md).

## 14. Ce que le Rust doit reproduire (synthèse)

1. Shell natif : fenêtre, tray, menu, deep links, auto-start, keybinds globaux, notifications.
2. Persistance instance (atomique) + picker.
3. Cycle de vie fenêtre (quitter=cacher, état unique, recréation).
4. Registre IPC → API core↔UI.
5. Mises à jour avec capability probe (ou gap documenté).
6. Durcissement (isolation, navigation policy, screen-share gate).
7. Activité/présence.

**AMBIGU** : le renderer Electron charge le bundle web — un client Rust natif (Iced/egui) n'aura PAS ce bundle ; la parité visuelle exige de reconstruire l'UI. C'est le choix central Phase 2 (voir rust-stack.md).

VERDICT: COMPLETE
