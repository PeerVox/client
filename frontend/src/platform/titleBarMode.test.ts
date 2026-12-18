import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { titleBarMode } from './platform';

const UA = vi.spyOn(navigator, 'userAgent', 'get');
const setShell = (opts: { tauri?: boolean; platform?: string }) => {
  if (opts.tauri) (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  if (opts.platform) (window as unknown as { backspace: unknown }).backspace = { platform: opts.platform };
};

describe('titleBarMode', () => {
  beforeEach(() => UA.mockReturnValue('Mozilla/5.0 (X11; Linux x86_64)'));
  afterEach(() => {
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
    delete (window as { backspace?: unknown }).backspace;
  });

  it('navigateur : aucune barre', () => {
    expect(titleBarMode()).toBe('none');
  });
  it('Electron : bande vide (contrôles natifs)', () => {
    setShell({ platform: 'win32' });
    expect(titleBarMode()).toBe('electron');
  });
  it.each(['win32', 'linux'])('Tauri %s : barre custom', (platform) => {
    setShell({ tauri: true, platform });
    expect(titleBarMode()).toBe('custom');
  });
  it('Tauri macOS : décorations natives, pas de barre custom', () => {
    setShell({ tauri: true, platform: 'darwin' });
    expect(titleBarMode()).toBe('none');
  });
  it.each([
    'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36',
    'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15',
  ])('Tauri mobile : jamais de contrôles desktop (%s)', (ua) => {
    UA.mockReturnValue(ua);
    setShell({ tauri: true, platform: 'linux' });
    expect(titleBarMode()).toBe('none');
  });
});
