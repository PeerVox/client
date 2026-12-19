import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, renderHook } from '@testing-library/react';

const toggleFullscreen = vi.fn();
vi.mock('./windowControls', () => ({ windowControls: { toggleFullscreen: (...a: unknown[]) => toggleFullscreen(...a) } }));

import { useFullscreenShortcut } from './useFullscreenShortcut';

const w = window as unknown as Record<string, unknown>;
function setup(opts: { tauri: boolean; platform?: string; ua?: string }) {
  if (opts.tauri) w.__TAURI_INTERNALS__ = {}; else delete w.__TAURI_INTERNALS__;
  w.backspace = opts.tauri ? { platform: opts.platform ?? 'win32' } : undefined;
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(opts.ua ?? 'Mozilla/5.0 (Windows NT 10.0)');
}

describe('useFullscreenShortcut', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    toggleFullscreen.mockReset();
    delete w.__TAURI_INTERNALS__;
    delete w.backspace;
  });

  it('Tauri Windows : F11 bascule le plein écran, un échec est sans effet', () => {
    setup({ tauri: true });
    toggleFullscreen.mockRejectedValue(new Error('x'));
    renderHook(() => useFullscreenShortcut());
    fireEvent.keyDown(window, { key: 'F11' });
    fireEvent.keyDown(window, { key: 'a' });
    expect(toggleFullscreen).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['navigateur', { tauri: false }],
    ['macOS', { tauri: true, platform: 'darwin' }],
    ['mobile', { tauri: true, platform: 'linux', ua: 'Mozilla/5.0 (Linux; Android 14)' }],
  ])('%s : F11 ignoré', (_n, o) => {
    setup(o);
    renderHook(() => useFullscreenShortcut());
    fireEvent.keyDown(window, { key: 'F11' });
    expect(toggleFullscreen).not.toHaveBeenCalled();
  });
});
