import { useEffect } from 'react';
import { isElectronMac, isMobileOs, isTauriShell } from './platform';
import { windowControls } from './windowControls';

/** F11 -> plein écran (Tauri desktop Windows/Linux ; macOS a son bouton natif, mobile n'a pas de F11). */
export function fullscreenShortcutEnabled(): boolean {
  return isTauriShell() && !isMobileOs() && !isElectronMac();
}

export function useFullscreenShortcut(): void {
  useEffect(() => {
    if (!fullscreenShortcutEnabled()) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'F11') return;
      e.preventDefault();
      windowControls.toggleFullscreen().catch(() => {});
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
}
