export function isElectron(): boolean {
  return typeof window !== 'undefined' && typeof window.backspace !== 'undefined';
}

export function isElectronMac(): boolean {
  return isElectron() && window.backspace?.platform === 'darwin';
}

export function getElectronAPI(): BackspaceElectronAPI | null {
  return window.backspace ?? null;
}

/** Vrai dans une WebView Tauri (le bridge `window.backspace` y est fourni par `tauriBridge`). */
export function isTauriShell(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/**
 * Valeur par défaut de « partager l'audio » pour le partage d'écran.
 * Navigateur : oui (case du sélecteur). Electron : non (choix par tuile).
 * Tauri sous Windows (WebView2, Chromium) : oui, `getDisplayMedia({audio})`
 * propose l'audio système ; ailleurs, la capture audio n'est pas garantie
 * (WebKit) : non.
 */
export function defaultShareAudio(): boolean {
  if (!isElectron()) return true;
  return isTauriShell() && window.backspace?.platform === 'win32';
}
