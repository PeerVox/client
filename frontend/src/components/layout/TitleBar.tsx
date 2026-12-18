import { useCallback, useEffect, useState } from 'react';
import type { MouseEvent, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { windowControls } from '../../platform/windowControls';

/**
 * Barre de titre desktop (Tauri, Windows/Linux : fenêtre sans décorations).
 * Rendue par App uniquement si `titleBarMode() === 'custom'`.
 *
 * - Glisser : `data-tauri-drag-region` (nécessite la permission `core:window:allow-start-dragging`).
 * - Double-clic sur la barre : maximiser/restaurer, géré ici (la permission
 *   `allow-internal-toggle-maximize` ne doit PAS être accordée, sinon double bascule).
 * - F11 : plein écran via `window_fullscreen` (sans effet tant que la commande n'existe pas).
 */
const BUTTON =
  'h-full flex items-center justify-center text-txt-secondary transition-colors ' +
  'hover:bg-white/[0.08] hover:text-txt-primary active:bg-white/[0.14] ' +
  'focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-accent-primary';
const CLOSE_BUTTON = BUTTON.replace('hover:bg-white/[0.08] hover:text-txt-primary active:bg-white/[0.14]',
  'hover:bg-accent-rose hover:text-white active:bg-accent-rose/80');
const BUTTON_WIDTH = 'calc(46px / var(--interface-scale))';

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
      {children}
    </svg>
  );
}

export function TitleBar() {
  const { t } = useTranslation('desktop');
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | null = null;
    windowControls.isMaximized().then((m) => { if (alive) setMaximized(m); }).catch(() => {});
    windowControls.onMaximizedChange((m) => { if (alive) setMaximized(m); })
      .then((off) => { if (alive) unlisten = off; else off(); })
      .catch(() => {});
    return () => { alive = false; unlisten?.(); };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'F11') return;
      e.preventDefault();
      windowControls.toggleFullscreen().catch(() => {});
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const toggleMaximize = useCallback(async () => {
    try {
      await windowControls.toggleMaximize();
    } catch (err) {
      console.error('[TitleBar] toggleMaximize failed:', err);
      return;
    }
    // L'état réel prime ; à défaut de commande, on bascule localement.
    windowControls.isMaximized().then(setMaximized).catch(() => setMaximized((m) => !m));
  }, []);

  const onDoubleClick = (e: MouseEvent<HTMLDivElement>) => {
    if (e.target === e.currentTarget) void toggleMaximize();
  };

  const run = (action: () => Promise<void>, name: string) => () => {
    action().catch((err) => console.error(`[TitleBar] ${name} failed:`, err));
  };

  return (
    <div
      data-tauri-drag-region
      onDoubleClick={onDoubleClick}
      className="flex-shrink-0 flex items-stretch justify-between bg-surface-base border-b border-border-hard select-none"
      style={{ height: 'var(--titlebar-inset)', borderBottomWidth: 'calc(1px / var(--interface-scale))' }}
    >
      <span className="pl-3 flex items-center text-xs font-medium text-txt-tertiary pointer-events-none">Backspace</span>
      <div role="group" aria-label={t('window.controls')} className="flex items-stretch">
        <button type="button" className={BUTTON} style={{ width: BUTTON_WIDTH }}
          aria-label={t('window.minimize')} title={t('window.minimize')}
          onClick={run(windowControls.minimize, 'minimize')}>
          <Icon><path d="M0 5h10" /></Icon>
        </button>
        <button type="button" className={BUTTON} style={{ width: BUTTON_WIDTH }}
          aria-label={maximized ? t('window.restore') : t('window.maximize')}
          title={maximized ? t('window.restore') : t('window.maximize')}
          onClick={() => void toggleMaximize()}>
          {maximized
            ? <Icon><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" /></Icon>
            : <Icon><rect x="0.5" y="0.5" width="9" height="9" /></Icon>}
        </button>
        <button type="button" className={CLOSE_BUTTON} style={{ width: BUTTON_WIDTH }}
          aria-label={t('window.close')} title={t('window.close')}
          onClick={run(windowControls.close, 'close')}>
          <Icon><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" /></Icon>
        </button>
      </div>
    </div>
  );
}
