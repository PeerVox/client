// Adaptateur fin Electron -> Tauri 2 (M1).
//
// Le frontend upstream détecte le shell via `window.peervox` (cf. platform.ts,
// electron.d.ts). Plutôt que de modifier la trentaine de fichiers qui l'utilisent,
// on fournit ici le même objet, branché sur des commandes Tauri `invoke()`.
// Seules les API sans équivalent encore implémenté sont des no-op sûrs
// (valeurs neutres) : voir analysis/M0-TAURI-AUDIT.md pour la suite (M2+).
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { setHomeInstance } from './homeInstance';
import { installInstanceRouting } from './instanceRouting';
import { isTauriShell } from './platform';
import type { NotificationOptions } from './notifications';
import { pttShortcutFromKeybinds } from './pttShortcut';
import * as tauriUpdater from './tauriUpdater';

/** Drapeau de session : au prochain démarrage, afficher le sélecteur d'instance prérempli. */
export const CHANGE_INSTANCE_FLAG = 'backspace_change_instance';

type Unsubscribe = () => void;
const noopUnsub = (): Unsubscribe => () => {};

function platform(): PeerVoxElectronAPI['platform'] {
  const p = navigator.userAgent;
  if (/Windows/i.test(p)) return 'win32';
  if (/Mac OS X|Macintosh/i.test(p)) return 'darwin';
  return 'linux';
}

const clickListeners = new Set<(o: NotificationOptions) => void>();
let clickBridgeStarted = false;

/** Ne garde que des identifiants texte : la charge utile peut venir du côté natif. */
function sanitizeClick(raw: unknown): NotificationOptions | null {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const out: NotificationOptions = {};
  for (const k of ['channelId', 'spaceId', 'userId'] as const) {
    if (typeof r[k] === 'string' && r[k]) out[k] = r[k] as string;
  }
  return out.channelId || out.userId ? out : null;
}

/** Le Rust valide des Snowflake (chiffres) et rejette la notification sinon : on omet les ids invalides (ex. `@me`). */
/** `userId` est indispensable au clic : sans lui, le contrôleur n'a pas de cible (`localClickTarget`). */
function nativeNotificationIds(options?: NotificationOptions): { channelId?: string; spaceId?: string; userId?: string } {
  const isId = (v: unknown): v is string => typeof v === 'string' && /^\d+$/.test(v);
  const ids: { channelId?: string; spaceId?: string; userId?: string } = {};
  if (isId(options?.channelId)) {
    ids.channelId = options.channelId;
    if (isId(options.spaceId)) ids.spaceId = options.spaceId;
  }
  if (isId(options?.userId)) ids.userId = options.userId;
  return ids;
}

function emitNotificationClick(raw: unknown): void {
  const options = sanitizeClick(raw);
  if (options) clickListeners.forEach((cb) => cb(options));
}

function ensureClickEventBridge(): void {
  if (clickBridgeStarted) return;
  clickBridgeStarted = true;
  void Promise.resolve(listen<unknown>('peervox://notification-click', (e) => emitNotificationClick(e.payload))).catch(() => {
    clickBridgeStarted = false;
  });
}

/** Les écritures du coffre partent dans l'ordre des appels : Tauri exécute les commandes en parallèle. */
let vaultQueue: Promise<unknown> = Promise.resolve();
function vaultWrite(command: string, args: Record<string, string>): Promise<boolean> {
  const done = vaultQueue.then(() => invoke(command, args)).then(() => true, () => false);
  vaultQueue = done;
  return done;
}

function buildBridge(): PeerVoxElectronAPI {
  return {
    platform: platform(),
    // Fenêtre : commandes Rust étroites (pas de permission core:window générique).
    minimize: () => void invoke('window_minimize'),
    maximize: () => void invoke('window_toggle_maximize'),
    close: () => void invoke('window_close'),

    // Notification native via la commande Rust `send_notification` ; repli sur
    // l'API Notification de la WebView si la commande échoue (ex. refus de l'OS).
    // Le clic natif (Linux, Windows, macOS : `on_action("tap")` du plugin) revient par
    // l'événement `peervox://notification-click`, avec les identifiants passés ici.
    showNotification: (title, body, options) => {
      invoke('send_notification', { title, body, ...nativeNotificationIds(options) }).catch(() => {
        if ('Notification' in window && Notification.permission === 'granted') {
          const n = new Notification(title, { body });
          n.onclick = () => {
            n.close();
            window.focus();
            if (options) emitNotificationClick(options);
          };
        }
      });
    },
    onNotificationClick: (cb) => {
      clickListeners.add(cb);
      ensureClickEventBridge();
      return () => void clickListeners.delete(cb);
    },
    // Badge (pastille d'icône / superposition barre des tâches) : commande Rust `set_badge_count`.
    setBadgeCount: (count) => {
      invoke('set_badge_count', { count: Math.max(0, Math.floor(Number.isFinite(count) ? count : 0)) }).catch(() => {});
    },

    // Mise à jour : contrôleur `tauriUpdater` (commandes Rust `update_*`). Les
    // canaux historiques par événement n'existent pas ici : l'instantané suffit.
    onUpdateAvailable: () => {},
    onUpdateDownloaded: () => {},
    onUpdateError: () => {},
    installUpdate: () => tauriUpdater.installUpdate(),
    checkForUpdates: () => {
      void tauriUpdater.checkForUpdates().catch(() => {});
    },
    getVersion: () => invoke<string>('app_version'),
    getUpdateStatus: async () => tauriUpdater.getSnapshot(),
    onUpdateStatusChanged: (cb) => tauriUpdater.subscribe(cb),
    dismissUpdate: (version) => tauriUpdater.dismiss(version),

    onWindowFocusChange: (cb) => {
      // Sans écoute du focus, les notifications restent actives en arrière-plan : on ignore l'échec.
      void Promise.resolve(getCurrentWindow().onFocusChanged(({ payload }) => cb(payload))).catch(() => {});
    },

    // Jetons des instances distantes : trousseau de l'OS (src-tauri/src/vault.rs).
    // Le jeton de session de l'instance d'accueil suit son propre chemin (sessionToken.ts).
    isSecureTokenStorageAvailable: () => invoke<boolean>('vault_available'),
    getSecureToken: (key) => invoke<string | null>('vault_load', { key }),
    setSecureToken: (key, value) => vaultWrite('vault_store', { key, value }),
    deleteSecureToken: (key) => vaultWrite('vault_delete', { key }),

    onDeepLink: () => {},
    setConnectedOrigins: () => {},
    onOpenInternalRoute: noopUnsub,

    // Partage d'écran : pas d'équivalent Tauri (audit M0), non disponible.
    onScreenShareSources: () => {},
    selectScreenSource: () => {},

    getInstanceUrl: () => invoke<string | null>('instance_url_get'),
    setInstanceUrl: (url) => invoke('instance_url_set', { url }),
    // Après effacement, on recharge : bootInstance() réaffiche le sélecteur d'instance.
    clearInstanceUrl: async () => {
      await invoke('instance_url_clear');
      window.location.reload();
    },

    // Démarrage automatique : commandes Rust autostart_*. Pas de « démarrer réduit »
    // côté Rust : `startMinimized` reste false (le panneau masque ce réglage sous Tauri).
    getAutoLaunchSettings: async () => ({
      openAtLogin: await invoke<boolean>('autostart_is_enabled').catch(() => false),
      startMinimized: false,
    }),
    setAutoLaunchSettings: async (settings) => {
      if (typeof settings.openAtLogin === 'boolean') {
        await invoke('autostart_set_enabled', { enabled: settings.openAtLogin });
      }
      return {
        openAtLogin: await invoke<boolean>('autostart_is_enabled').catch(() => false),
        startMinimized: false,
      };
    },

    onActivityDetected: noopUnsub,
    getCurrentActivity: async () => null,

    // PTT global (Rust `ptt_set_shortcut`) : seul pushToTalk est global ;
    // les autres actions restent locales à la fenêtre (useKeybinds).
    // `true` = raccourci enregistré par l'OS (le relâchement hors fenêtre est géré côté natif).
    syncKeybinds: async (keybinds) => {
      const shortcut = pttShortcutFromKeybinds(keybinds);
      try {
        await invoke('ptt_set_shortcut', { shortcut });
        return shortcut !== null;
      } catch {
        return false;
      }
    },
    onKeybindAction: (cb) => {
      let off: UnlistenFn | null = null;
      let stopped = false;
      void Promise.resolve(listen<unknown>('peervox://keybind-action', (e) => {
        const p = e.payload as { actionId?: unknown; pressed?: unknown } | null;
        if (p && p.actionId === 'pushToTalk' && typeof p.pressed === 'boolean') cb({ actionId: p.actionId, pressed: p.pressed });
      })).then((u) => { if (stopped) u(); else off = u; }).catch(() => {});
      return () => { stopped = true; off?.(); };
    },
    onAccessibilityStatus: noopUnsub,
    // Repli du PTT global sous Wayland (portail GlobalShortcuts refusé ou absent).
    onKeybindHookError: (cb) => {
      let off: UnlistenFn | null = null;
      let stopped = false;
      void Promise.resolve(listen<unknown>('peervox://keybind-hook-error', (e) => {
        const p = e.payload as { message?: unknown } | null;
        if (p && typeof p.message === 'string' && p.message) cb({ message: p.message });
      })).then((u) => { if (stopped) u(); else off = u; }).catch(() => {});
      return () => { stopped = true; off?.(); };
    },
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
    // « Changer d'instance » depuis la page de connexion : réaffiche le sélecteur,
    // prérempli avec l'instance actuelle (sans l'oublier : Annuler la conserve).
    recoveryAction: (action) => {
      if (action !== 'change-instance') return;
      try { sessionStorage.setItem(CHANGE_INSTANCE_FLAG, '1'); } catch { /* repli : rien */ }
      window.location.reload();
    },
  };
}

/** Installe `window.peervox` uniquement dans une WebView Tauri. */
export function installTauriBridge(): void {
  if (!isTauriShell()) return;
  if (window.peervox) return;
  window.peervox = buildBridge();
  tauriUpdater.startAutoChecks();
}

export interface NativeUser {
  id: string;
  username: string;
  displayName: string | null;
  avatar: string | null;
  status: string;
  isAdmin: boolean;
}
export interface NativeAuth { origin: string; user: NativeUser }
export interface NativeSpace { id: string; name: string; ownerId: string; createdAt: number }
export interface NativeChannel { id: string; spaceId: string; name: string; type: 'text' | 'voice'; position: number }
export interface NativeMessage {
  id: string; channelId: string; userId: string; content: string | null;
  createdAt: number; editedAt: number | null; user: NativeUser | null;
}
export interface NativeSnapshot { origin: string; user: NativeUser; spaces: NativeSpace[] }

/**
 * Commandes Rust (src-tauri/src/commands.rs). Le jeton reste côté Rust
 * (trousseau) ; JS ne reçoit que des vues publiques.
 */
export const nativeApi = {
  authLogin: (instance: string, username: string, password: string) =>
    invoke<NativeAuth>('auth_login', { instance, username, password }),
  authRegister: (instance: string, username: string, password: string, inviteToken?: string) =>
    invoke<NativeAuth>('auth_register', { instance, username, password, inviteToken }),
  authRestore: (instance: string) => invoke<NativeAuth | null>('auth_restore', { instance }),
  authLogout: (instance: string) => invoke<void>('auth_logout', { instance }),
  sessionStatus: (instance: string) => invoke<NativeAuth | null>('session_status', { instance }),
  spacesList: (instance: string) => invoke<NativeSpace[]>('spaces_list', { instance }),
  channelsList: (instance: string, spaceId: string) => invoke<NativeChannel[]>('channels_list', { instance, spaceId }),
  messagesList: (instance: string, channelId: string, before?: string, limit?: number) =>
    invoke<NativeMessage[]>('messages_list', { instance, channelId, before, limit }),
  messagesSend: (instance: string, channelId: string, content: string) =>
    invoke<NativeMessage>('messages_send', { instance, channelId, content }),
  onSessionRestored: (cb: (snapshot: NativeSnapshot) => void): Promise<UnlistenFn> =>
    listen<NativeSnapshot>('peervox://session-restored', (e) => cb(e.payload)),
  onRestoreUnavailable: (cb: (reason: string) => void): Promise<UnlistenFn> =>
    listen<string>('peervox://session-restore-unavailable', (e) => cb(e.payload)),
};

/**
 * Résout l'instance configurée (persistée côté Rust) et active le routage des
 * URLs relatives. `null` hors Tauri (rien à faire) ou sans instance (sélecteur).
 */
export async function bootInstance(): Promise<{ tauri: boolean; instance: string | null }> {
  if (!isTauriShell()) return { tauri: false, instance: null };
  const instance = await invoke<string | null>('instance_url_get').catch(() => null);
  if (instance) {
    setHomeInstance(instance);
    installInstanceRouting(instance);
  }
  return { tauri: true, instance };
}

installTauriBridge();
