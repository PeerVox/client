import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));

const flush = () => new Promise((r) => setTimeout(r, 0));

async function load(tauri: boolean) {
  vi.resetModules();
  invoke.mockReset();
  localStorage.clear();
  if (tauri) (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  else delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  const home = await import('./homeInstance');
  home.setHomeInstance('https://inst.example');
  return import('./sessionToken');
}

describe('sessionToken hors Tauri', () => {
  it('reste sur localStorage, sans invoke', async () => {
    const m = await load(false);
    m.setSessionToken('t1');
    expect(localStorage.getItem('backspace_token')).toBe('t1');
    expect(m.getSessionToken()).toBe('t1');
    m.clearSessionToken();
    expect(localStorage.getItem('backspace_token')).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe('sessionToken sous Tauri', () => {
  beforeEach(() => { vi.restoreAllMocks(); });

  it('set : trousseau (origine d\'instance), mémoire, jamais de localStorage', async () => {
    const m = await load(true);
    invoke.mockResolvedValue(undefined);
    m.setSessionToken('secret');
    await flush();
    expect(invoke).toHaveBeenCalledWith('token_store', { origin: 'https://inst.example', token: 'secret' });
    expect(m.getSessionToken()).toBe('secret');
    expect(localStorage.getItem('backspace_token')).toBeNull();
  });

  it('set : repli localStorage si le trousseau échoue (session conservée)', async () => {
    const m = await load(true);
    invoke.mockRejectedValue('keyring indisponible');
    m.setSessionToken('secret');
    await flush();
    expect(m.getSessionToken()).toBe('secret');
    expect(localStorage.getItem('backspace_token')).toBe('secret');
  });

  it('clear : mémoire, localStorage et trousseau', async () => {
    const m = await load(true);
    invoke.mockResolvedValue(undefined);
    m.setSessionToken('secret');
    localStorage.setItem('backspace_token', 'old');
    m.clearSessionToken();
    expect(m.getSessionToken()).toBeNull();
    expect(localStorage.getItem('backspace_token')).toBeNull();
    expect(invoke).toHaveBeenLastCalledWith('token_delete', { origin: 'https://inst.example' });
  });

  it('load : lit le trousseau et purge un éventuel ancien jeton localStorage', async () => {
    const m = await load(true);
    localStorage.setItem('backspace_token', 'old');
    invoke.mockResolvedValue('from-keychain');
    await expect(m.loadSessionToken()).resolves.toBe('from-keychain');
    expect(invoke).toHaveBeenCalledWith('token_load', { origin: 'https://inst.example' });
    expect(m.getSessionToken()).toBe('from-keychain');
    expect(localStorage.getItem('backspace_token')).toBeNull();
  });

  it('load : migre un jeton localStorage vers le trousseau puis l\'efface', async () => {
    const m = await load(true);
    localStorage.setItem('backspace_token', 'legacy');
    invoke.mockImplementation(async (cmd: string) => (cmd === 'token_load' ? null : undefined));
    await expect(m.loadSessionToken()).resolves.toBe('legacy');
    await flush();
    expect(invoke).toHaveBeenCalledWith('token_store', { origin: 'https://inst.example', token: 'legacy' });
    expect(localStorage.getItem('backspace_token')).toBeNull();
    expect(m.getSessionToken()).toBe('legacy');
  });

  it('load : migration en échec => le jeton reste en localStorage (session non perdue)', async () => {
    const m = await load(true);
    localStorage.setItem('backspace_token', 'legacy');
    invoke.mockImplementation(async (cmd: string) => { if (cmd === 'token_load') return null; throw new Error('x'); });
    await expect(m.loadSessionToken()).resolves.toBe('legacy');
    await flush();
    expect(localStorage.getItem('backspace_token')).toBe('legacy');
  });

  it('load : trousseau en erreur et rien en localStorage => null', async () => {
    const m = await load(true);
    invoke.mockRejectedValue('x');
    await expect(m.loadSessionToken()).resolves.toBeNull();
  });
});
