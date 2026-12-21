// Contrôles de fenêtre Tauri : noms de commandes = contrat avec le natif (src-tauri).
// Existantes : window_minimize, window_toggle_maximize, window_close.
// À fournir (WIN-2) : window_is_maximized -> bool, window_fullscreen (toggle),
// événement `backspace://window-maximized` (payload bool) à chaque changement.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export const windowControls = {
  minimize: () => invoke<void>('window_minimize'),
  toggleMaximize: () => invoke<void>('window_toggle_maximize'),
  close: () => invoke<void>('window_close'),
  isMaximized: () => invoke<boolean>('window_is_maximized'),
  toggleFullscreen: () => invoke<void>('window_fullscreen'),
  // Builds RC/diagnostic uniquement : la commande répond une erreur hors feature `devtools`.
  toggleDevtools: () => invoke<void>('toggle_devtools'),
  onMaximizedChange: (cb: (maximized: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>('backspace://window-maximized', (e) => cb(e.payload)),
};
