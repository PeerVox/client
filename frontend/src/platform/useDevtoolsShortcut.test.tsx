import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, renderHook } from '@testing-library/react';

const toggleDevtools = vi.fn();
vi.mock('./windowControls', () => ({ windowControls: { toggleDevtools: (...a: unknown[]) => toggleDevtools(...a) } }));

import { useDevtoolsShortcut } from './useDevtoolsShortcut';

const w = window as unknown as Record<string, unknown>;
function setup(opts: { tauri: boolean; ua?: string }) {
  if (opts.tauri) w.__TAURI_INTERNALS__ = {}; else delete w.__TAURI_INTERNALS__;
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(opts.ua ?? 'Mozilla/5.0 (Windows NT 10.0)');
}

describe('useDevtoolsShortcut', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    toggleDevtools.mockReset();
    delete w.__TAURI_INTERNALS__;
  });

  it('Tauri : Ctrl+Shift+I bascule les devtools, un échec est sans effet', () => {
    setup({ tauri: true });
    toggleDevtools.mockRejectedValue(new Error('x'));
    renderHook(() => useDevtoolsShortcut());
    fireEvent.keyDown(window, { code: 'KeyI', ctrlKey: true, shiftKey: true });
    fireEvent.keyDown(window, { code: 'KeyI', ctrlKey: true });
    fireEvent.keyDown(window, { code: 'KeyA', ctrlKey: true, shiftKey: true });
    expect(toggleDevtools).toHaveBeenCalledTimes(1);
  });

  it('macOS : Cmd+Option+I bascule aussi les devtools', () => {
    setup({ tauri: true, ua: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)' });
    toggleDevtools.mockResolvedValue(undefined);
    renderHook(() => useDevtoolsShortcut());
    fireEvent.keyDown(window, { code: 'KeyI', metaKey: true, altKey: true });
    fireEvent.keyDown(window, { code: 'KeyI', metaKey: true });
    expect(toggleDevtools).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['navigateur', { tauri: false }],
    ['mobile', { tauri: true, ua: 'Mozilla/5.0 (Linux; Android 14)' }],
  ])('%s : Ctrl+Shift+I ignoré', (_n, o) => {
    setup(o);
    renderHook(() => useDevtoolsShortcut());
    fireEvent.keyDown(window, { code: 'KeyI', ctrlKey: true, shiftKey: true });
    expect(toggleDevtools).not.toHaveBeenCalled();
  });
});