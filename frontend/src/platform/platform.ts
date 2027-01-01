export function isElectron(): boolean {
  return typeof window !== 'undefined' && typeof window.peervox !== 'undefined';
}

export function isElectronMac(): boolean {
  return isElectron() && window.peervox?.platform === 'darwin';
}

export function getElectronAPI(): PeerVoxElectronAPI | null {
  return window.peervox ?? null;
}

/** Vrai dans une WebView Tauri (le bridge `window.peervox` y est fourni par `tauriBridge`). */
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
  return isTauriShell() && window.peervox?.platform === 'win32';
}

/** Plateformes dont la fenêtre garde les décorations natives (feux tricolores macOS). */
const NATIVE_DECORATION_PLATFORMS: ReadonlyArray<PeerVoxElectronAPI['platform']> = ['darwin'];

/** Linux de bureau (pas Android), d'après l'user-agent. */
export function isLinuxDesktop(): boolean {
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  return /linux/i.test(ua) && !/android/i.test(ua);
}

/** Android / iOS (shell mobile Tauri) : jamais de contrôles de fenêtre desktop. */
export function isMobileOs(): boolean {
  return typeof navigator !== 'undefined' && /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
}

/** Application mobile (shell Tauri sous Android ou iOS). */
export function isMobileApp(): boolean {
  return isTauriShell() && isMobileOs();
}

/** Application macOS (un iPhone se dit aussi « darwin »). */
export function isMacApp(): boolean {
  return isTauriShell() && isElectronMac() && !isMobileOs();
}

/**
 * Contraintes pour ouvrir le micro sans réglage particulier. Sur Mac, WebKit demande l'anti-écho
 * par défaut, et avec lui le mode voix du système : qualité et volume de tout le son changent.
 */
export function plainMicConstraints(): true | MediaTrackConstraints {
  return isMacApp() ? { echoCancellation: false } : true;
}

/**
 * Barre de titre réservée en haut de la fenêtre :
 *  - `electron` : bande vide, les contrôles sont dessinés par Electron (overlay natif) ;
 *  - `custom`   : TitleBar React (Tauri Windows/Linux, fenêtre sans décorations) ;
 *  - `none`     : navigateur, mobile, ou décorations natives (macOS).
 * On se base sur l'OS et non sur la largeur : la fenêtre desktop peut descendre sous le
 * breakpoint mobile (minWidth 720 < 768) sans perdre ses contrôles.
 */
export type TitleBarMode = 'none' | 'electron' | 'custom';

/**
 * Barre custom active : `decorations: false` côté Rust (tauri.conf.json) et les décorations
 * natives ne sont rétablies que sur macOS (NATIVE_DECORATION_PLATFORMS). Windows/Linux
 * affichent donc leurs contrôles via <TitleBar />. Validation WebView2/WebKitGTK réelle :
 * artefacts rc taggés. Repli : remettre à `false` ET restaurer les décorations natives côté Rust.
 */
export const CUSTOM_TITLE_BAR_ENABLED = true;
export function titleBarMode(): TitleBarMode {
  if (!isElectron()) return 'none';
  if (!isTauriShell()) return 'electron';
  if (!CUSTOM_TITLE_BAR_ENABLED || isMobileOs()) return 'none';
  const platform = window.peervox?.platform;
  if (platform && NATIVE_DECORATION_PLATFORMS.includes(platform)) return 'none';
  return 'custom';
}

/**
 * Show the desktop app's instance picker without forgetting the saved
 * instance: the picker pre-fills it and offers Cancel, and the saved URL only
 * changes when the user connects somewhere else. This is the recovery bridge's
 * 'change-instance' action, the same path the tray and macOS menu items take,
 * so it needs nothing newer from the desktop app than the recovery bridge.
 * `clearInstanceUrl` is the destructive variant (the picker opens empty).
 */
export function openInstancePicker(): void {
  window.peervox?.recoveryAction('change-instance');
}
