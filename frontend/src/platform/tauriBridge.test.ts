import { describe, expect, it, vi, beforeEach } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));

describe('tauriBridge', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    delete (window as { backspace?: unknown }).backspace;
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("n'installe rien hors Tauri", async () => {
    await import('./tauriBridge');
    expect(window.backspace).toBeUndefined();
  });

  it('installe window.backspace dans Tauri et route vers invoke()', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue('0.1.0');
    await import('./tauriBridge');
    expect(window.backspace).toBeDefined();
    await expect(window.backspace!.getVersion()).resolves.toBe('0.1.0');
    expect(invoke).toHaveBeenCalledWith('app_version');
    window.backspace!.close();
    expect(invoke).toHaveBeenCalledWith('window_close');
    await window.backspace!.setInstanceUrl('https://x.example');
    expect(invoke).toHaveBeenCalledWith('instance_url_set', { url: 'https://x.example' });
  });
});
