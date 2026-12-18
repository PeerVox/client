// Adaptateur fin Electron -> Tauri 2 (M1).
//
// Le frontend upstream détecte le shell via `window.backspace` (cf. platform.ts,
// electron.d.ts). Plutôt que de modifier la trentaine de fichiers qui l'utilisent,
// on fournit ici le même objet, branché sur des commandes Tauri `invoke()`.
// Seules les API sans équivalent encore implémenté sont des no-op sûrs
// (valeurs neutres) : voir analysis/M0-TAURI-AUDIT.md pour la suite (M2+).
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

type Unsubscribe = () => void;
const noopUnsub = (): Unsubscribe => () => {};

function platform(): BackspaceElectronAPI['platform'] {
  const p = navigator.userAgent;
  if (/Windows/i.test(p)) return 'win32';
  if (/Mac OS X|Macintosh/i.test(p)) return 'darwin';
  return 'linux';
}

function buildBridge(): BackspaceElectronAPI {
  return {
    platform: platform(),
    // Fenêtre : commandes Rust étroites (pas de permission core:window générique).
    minimize: () => void invoke('window_minimize'),
    maximize: () => void invoke('window_toggle_maximize'),
    close: () => void invoke('window_close'),

    // M2 : plugin notification. En attendant, rien n'est affiché.
    showNotification: () => {},
    setBadgeCount: () => {},

    // M3 : plugin updater.
    onUpdateAvailable: () => {},
    onUpdateDownloaded: () => {},
    onUpdateError: () => {},
    installUpdate: () => {},
    checkForUpdates: () => {},
    getVersion: () => invoke<string>('app_version'),

    onWindowFocusChange: (cb) => {
      void getCurrentWindow().onFocusChanged(({ payload }) => cb(payload));
    },

    onDeepLink: () => {},
    setConnectedOrigins: () => {},
    onOpenInternalRoute: noopUnsub,

    // Partage d'écran : pas d'équivalent Tauri (audit M0), non disponible.
    onScreenShareSources: () => {},
    selectScreenSource: () => {},

    getInstanceUrl: () => invoke<string | null>('instance_url_get'),
    setInstanceUrl: (url) => invoke('instance_url_set', { url }),
    clearInstanceUrl: () => invoke('instance_url_clear'),

    getAutoLaunchSettings: async () => ({ openAtLogin: false, startMinimized: false }),
    setAutoLaunchSettings: async () => ({ openAtLogin: false, startMinimized: false }),

    onActivityDetected: noopUnsub,
    getCurrentActivity: async () => null,

    syncKeybinds: async () => false,
    onKeybindAction: noopUnsub,
    onAccessibilityStatus: noopUnsub,
    onKeybindHookError: noopUnsub,
    checkAccessibility: async () => true,

    rendererReady: () => {},
    getRecoveryState: async () => ({
      mode: 'normal',
      reason: null,
      updateState: 'idle',
      updateVersion: null,
      lastUpdateError: null,
      lastCheckResult: null,
    }),
    onRecoveryStateChanged: noopUnsub,
    recoveryAction: () => {},
  };
}

/** Installe `window.backspace` uniquement dans une WebView Tauri. */
export function installTauriBridge(): void {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
  if (window.backspace) return;
  window.backspace = buildBridge();
}

installTauriBridge();
