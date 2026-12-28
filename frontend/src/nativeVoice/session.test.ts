import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn(() => Promise.reject(new Error('absent'))));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

import { ensureNativeEngine } from './session';

const MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko)';
const WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36';

function shell(platform: string, userAgent: string, tauri = true): void {
  const w = window as unknown as Record<string, unknown>;
  w.peervox = { platform };
  if (tauri) w.__TAURI_INTERNALS__ = {};
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(userAgent);
}

afterEach(() => {
  const w = window as unknown as Record<string, unknown>;
  delete w.peervox;
  delete w.__TAURI_INTERNALS__;
  invoke.mockClear();
  vi.restoreAllMocks();
});

describe('ensureNativeEngine', () => {
  it('starts the engine in the macOS application, and falls back when it is missing', async () => {
    shell('darwin', MAC);
    expect(await ensureNativeEngine()).toBeNull();
    expect(invoke).toHaveBeenCalledWith('voice_engine');
  });

  it.each([
    ['iPhone', 'darwin', IPHONE, true],
    ['Windows', 'win32', WINDOWS, true],
    ['Safari, outside the application', 'darwin', MAC, false],
  ])('leaves the call to the web view: %s', async (_name, platform, userAgent, tauri) => {
    shell(platform, userAgent, tauri);
    expect(await ensureNativeEngine()).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
  });
});
