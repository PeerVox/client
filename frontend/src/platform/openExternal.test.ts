import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));

describe('openExternal', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it('hors Tauri : window.open comme avant', async () => {
    const open = vi.spyOn(window, 'open').mockImplementation(() => null);
    const { openExternal } = await import('./openExternal');
    openExternal('https://a.example/x');
    expect(open).toHaveBeenCalledWith('https://a.example/x', '_blank', 'noopener');
    expect(invoke).not.toHaveBeenCalled();
    open.mockRestore();
  });

  it('Tauri : passe par plugin:opener|open_url, pas par window.open', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    const open = vi.spyOn(window, 'open').mockImplementation(() => null);
    const { openExternal } = await import('./openExternal');
    openExternal('https://a.example/x?y=1');
    expect(invoke).toHaveBeenCalledWith('plugin:opener|open_url', { url: 'https://a.example/x?y=1' });
    expect(open).not.toHaveBeenCalled();
    open.mockRestore();
  });

  it('Tauri : refuse http, javascript, file, data (et autres)', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    const { openExternal } = await import('./openExternal');
    for (const u of ['http://a.example', 'javascript:alert(1)', 'file:///etc/passwd', 'data:text/html,x', 'ftp://a.example', 'vbscript:x']) openExternal(u);
    expect(invoke).not.toHaveBeenCalled();
  });

  it('Tauri : accepte mailto: et tel:', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    const { openExternal } = await import('./openExternal');
    openExternal('mailto:a@b.example?subject=Salut');
    expect(invoke).toHaveBeenLastCalledWith('plugin:opener|open_url', { url: 'mailto:a@b.example?subject=Salut' });
    openExternal('tel:+33472000000');
    expect(invoke).toHaveBeenLastCalledWith('plugin:opener|open_url', { url: 'tel:+33472000000' });
  });

  it("Tauri : résout une URL relative sur l'instance d'accueil", async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    const { setHomeInstance } = await import('./homeInstance');
    setHomeInstance('https://inst.example');
    const { openExternal } = await import('./openExternal');
    openExternal('/api/uploads/a.png');
    expect(invoke).toHaveBeenCalledWith('plugin:opener|open_url', { url: 'https://inst.example/api/uploads/a.png' });
  });
});
