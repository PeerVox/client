import { describe, expect, it, vi, beforeEach } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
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

describe('nativeApi / bootInstance', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it('mappe les commandes avec des arguments camelCase', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(null);
    const { nativeApi } = await import('./tauriBridge');
    await nativeApi.authLogin('https://i.example', 'alice', 'pw');
    expect(invoke).toHaveBeenLastCalledWith('auth_login', { instance: 'https://i.example', username: 'alice', password: 'pw' });
    await nativeApi.channelsList('https://i.example', '42');
    expect(invoke).toHaveBeenLastCalledWith('channels_list', { instance: 'https://i.example', spaceId: '42' });
    await nativeApi.messagesList('https://i.example', '7', '9', 25);
    expect(invoke).toHaveBeenLastCalledWith('messages_list', { instance: 'https://i.example', channelId: '7', before: '9', limit: 25 });
    await nativeApi.messagesSend('https://i.example', '7', 'salut');
    expect(invoke).toHaveBeenLastCalledWith('messages_send', { instance: 'https://i.example', channelId: '7', content: 'salut' });
  });

  it("bootInstance : hors Tauri, rien ; sans instance, signale le sélecteur", async () => {
    let m = await import('./tauriBridge');
    await expect(m.bootInstance()).resolves.toEqual({ tauri: false, instance: null });
    vi.resetModules();
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(null);
    m = await import('./tauriBridge');
    await expect(m.bootInstance()).resolves.toEqual({ tauri: true, instance: null });
  });
});

describe('showNotification', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });

  it('passe par la commande Rust send_notification', async () => {
    invoke.mockResolvedValue(undefined);
    await import('./tauriBridge');
    window.backspace!.showNotification('Titre', 'Corps');
    expect(invoke).toHaveBeenCalledWith('send_notification', { title: 'Titre', body: 'Corps' });
  });

  it("se replie sur Notification si la commande échoue et que la permission est accordée", async () => {
    invoke.mockRejectedValue('indisponible');
    const ctor = vi.fn();
    vi.stubGlobal('Notification', Object.assign(ctor, { permission: 'granted' }));
    await import('./tauriBridge');
    window.backspace!.showNotification('T', 'B');
    await new Promise((r) => setTimeout(r, 0));
    expect(ctor).toHaveBeenCalledWith('T', { body: 'B' });
    vi.unstubAllGlobals();
  });
});

describe('mises à jour et changement d\'instance', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });

  it('annonce la capacité « external » (aucun bouton de mise à jour inopérant)', async () => {
    await import('./tauriBridge');
    const snap = await window.backspace!.getUpdateStatus!();
    expect(snap).toMatchObject({ capability: 'external', status: { phase: 'idle' } });
  });

  it("clearInstanceUrl efface côté Rust (puis recharge pour réafficher le sélecteur)", async () => {
    invoke.mockResolvedValue(undefined);
    await import('./tauriBridge');
    await window.backspace!.clearInstanceUrl();
    expect(invoke).toHaveBeenCalledWith('instance_url_clear');
  });
});
