import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { titleBarMode, CUSTOM_TITLE_BAR_ENABLED } from './platform';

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
  it('la barre custom est activée', () => {
    expect(CUSTOM_TITLE_BAR_ENABLED).toBe(true);
  });
  it.each(['win32', 'win64', 'linux'])('Tauri %s : barre custom', (platform) => {
    setShell({ tauri: true, platform });
    expect(titleBarMode()).toBe('custom');
  });
  it('Tauri darwin : décorations natives, aucune barre (pas de doublon)', () => {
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
