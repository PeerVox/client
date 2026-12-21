import { useEffect } from 'react';
import { isMobileOs, isTauriShell } from './platform';
import { windowControls } from './windowControls';

/**
 * Ctrl+Shift+I -> ouvre/ferme l'inspecteur web (devtools Tauri).
 * Réservé aux builds RC/diagnostic : la commande Rust `toggle_devtools` ne
 * répond qu'avec la feature Cargo `devtools` ; hors de ce build elle rejette
 * et l'appel est ignoré silencieusement (catch).
 */
export function devtoolsShortcutEnabled(): boolean {
  return isTauriShell() && !isMobileOs();
}

export function useDevtoolsShortcut(): void {
  useEffect(() => {
    if (!devtoolsShortcutEnabled()) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== 'KeyI' || !e.ctrlKey || !e.shiftKey) return;
      e.preventDefault();
      windowControls.toggleDevtools().catch(() => {});
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
}