import { describe, expect, it, vi, beforeEach } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
const listen = vi.fn();
vi.mock('@tauri-apps/api/event', () => ({ listen: (...a: unknown[]) => listen(...a) }));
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

  it('expose l\'instantané du contrôleur updater (capacité « auto », au repos)', async () => {
    await import('./tauriBridge');
    const snap = await window.backspace!.getUpdateStatus!();
    expect(snap).toMatchObject({ capability: 'auto', status: { phase: 'idle' } });
  });

  it('checkForUpdates appelle update_check et diffuse l\'instantané', async () => {
    invoke.mockImplementation(async (cmd: string) =>
      cmd === 'update_get_channel' ? 'stable' : { rid: 5, currentVersion: '1.0.0', version: '1.2.0' });
    await import('./tauriBridge');
    const seen: unknown[] = [];
    window.backspace!.onUpdateStatusChanged!((s) => seen.push(s));
    window.backspace!.checkForUpdates();
    await vi.waitFor(() => expect(seen.at(-1)).toMatchObject({ status: { phase: 'ready', version: '1.2.0' } }));
    expect(invoke).toHaveBeenCalledWith('update_check', { channel: 'stable' });
  });

  it("clearInstanceUrl efface côté Rust (puis recharge pour réafficher le sélecteur)", async () => {
    invoke.mockResolvedValue(undefined);
    await import('./tauriBridge');
    await window.backspace!.clearInstanceUrl();
    expect(invoke).toHaveBeenCalledWith('instance_url_clear');
  });
});

describe('clic de notification', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    listen.mockReset();
    listen.mockResolvedValue(() => {});
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });

  it("relaie l'événement natif backspace://notification-click aux abonnés (identifiants texte seulement)", async () => {
    await import('./tauriBridge');
    const cb = vi.fn();
    const off = window.backspace!.onNotificationClick!(cb);
    expect(listen).toHaveBeenCalledWith('backspace://notification-click', expect.any(Function));
    const handler = listen.mock.calls[0][1] as (e: { payload: unknown }) => void;
    handler({ payload: { channelId: '12', spaceId: '3', extra: 'x' } });
    expect(cb).toHaveBeenCalledWith({ channelId: '12', spaceId: '3' });
    handler({ payload: { channelId: 12 } });
    handler({ payload: null });
    expect(cb).toHaveBeenCalledTimes(1);
    off();
    handler({ payload: { channelId: '9' } });
    expect(cb).toHaveBeenCalledTimes(1);
  });

  it("n'écoute l'événement natif qu'une fois pour plusieurs abonnés", async () => {
    await import('./tauriBridge');
    window.backspace!.onNotificationClick!(vi.fn());
    window.backspace!.onNotificationClick!(vi.fn());
    expect(listen).toHaveBeenCalledTimes(1);
  });

  it('repli WebView : le clic de la Notification navigue avec les options passées', async () => {
    await import('./tauriBridge');
    const instances: { onclick?: () => void; close: () => void }[] = [];
    class FakeNotification {
      static permission = 'granted';
      onclick?: () => void;
      close = vi.fn();
      constructor() { instances.push(this); }
    }
    vi.stubGlobal('Notification', FakeNotification);
    invoke.mockRejectedValue(new Error('refus'));
    const cb = vi.fn();
    window.backspace!.onNotificationClick!(cb);
    window.backspace!.showNotification('t', 'b', { channelId: '5', spaceId: '1' });
    await vi.waitFor(() => expect(instances).toHaveLength(1));
    instances[0].onclick!();
    expect(cb).toHaveBeenCalledWith({ channelId: '5', spaceId: '1' });
    vi.unstubAllGlobals();
  });

  it('transmet channelId/spaceId (camelCase) à send_notification', async () => {
    await import('./tauriBridge');
    invoke.mockResolvedValue(undefined);
    window.backspace!.showNotification('t', 'b', { channelId: '123', spaceId: '45' });
    expect(invoke).toHaveBeenLastCalledWith('send_notification', { title: 't', body: 'b', channelId: '123', spaceId: '45' });
    window.backspace!.showNotification('t', 'b', { channelId: '123' });
    expect(invoke).toHaveBeenLastCalledWith('send_notification', { title: 't', body: 'b', channelId: '123' });
    window.backspace!.showNotification('t', 'b');
    expect(invoke).toHaveBeenLastCalledWith('send_notification', { title: 't', body: 'b' });
  });

  it("n'envoie pas d'identifiant non numérique (le Rust rejetterait la notification)", async () => {
    await import('./tauriBridge');
    invoke.mockResolvedValue(undefined);
    window.backspace!.showNotification('t', 'b', { channelId: '123', spaceId: '@me' });
    expect(invoke).toHaveBeenLastCalledWith('send_notification', { title: 't', body: 'b', channelId: '123' });
    window.backspace!.showNotification('t', 'b', { channelId: 'abc', spaceId: '4' });
    expect(invoke).toHaveBeenLastCalledWith('send_notification', { title: 't', body: 'b' });
  });
});

describe('PTT global', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    listen.mockReset();
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });
  const h = (code: string) => { let x = 5381; for (const c of code) x = ((x << 5) + x + c.charCodeAt(0)) | 0; return x >>> 0; };

  it('syncKeybinds transmet le raccourci PTT à ptt_set_shortcut et renvoie true', async () => {
    await import('./tauriBridge');
    invoke.mockResolvedValue(undefined);
    const ok = await window.backspace!.syncKeybinds([
      { actionId: 'pushToTalk', keys: [h('ControlLeft'), h('KeyV')] },
      { actionId: 'toggleMute', keys: [h('KeyM')] },
    ]);
    expect(invoke).toHaveBeenCalledWith('ptt_set_shortcut', { shortcut: 'Ctrl+KeyV' });
    expect(ok).toBe(true);
  });

  it('syncKeybinds([]) retire le raccourci ; échec Rust (déjà utilisé) = false sans exception', async () => {
    await import('./tauriBridge');
    invoke.mockResolvedValue(undefined);
    await expect(window.backspace!.syncKeybinds([])).resolves.toBe(false);
    expect(invoke).toHaveBeenLastCalledWith('ptt_set_shortcut', { shortcut: null });
    invoke.mockRejectedValue('Raccourci PTT indisponible');
    await expect(window.backspace!.syncKeybinds([{ actionId: 'pushToTalk', keys: [h('KeyV')] }])).resolves.toBe(false);
  });

  it('onKeybindAction relaie pressed/released de pushToTalk, filtre le reste, se désabonne', async () => {
    const unlisten = vi.fn();
    listen.mockResolvedValue(unlisten);
    await import('./tauriBridge');
    const cb = vi.fn();
    const off = window.backspace!.onKeybindAction(cb);
    expect(listen).toHaveBeenCalledWith('backspace://keybind-action', expect.any(Function));
    const handler = listen.mock.calls[0][1] as (e: { payload: unknown }) => void;
    handler({ payload: { actionId: 'pushToTalk', pressed: true } });
    handler({ payload: { actionId: 'pushToTalk', pressed: false } });
    handler({ payload: { actionId: 'disconnect', pressed: true } });
    handler({ payload: { actionId: 'pushToTalk', pressed: 'yes' } });
    handler({ payload: null });
    expect(cb.mock.calls).toEqual([[{ actionId: 'pushToTalk', pressed: true }], [{ actionId: 'pushToTalk', pressed: false }]]);
    await vi.waitFor(() => expect(listen).toHaveBeenCalled());
    await Promise.resolve();
    off();
    expect(unlisten).toHaveBeenCalled();
  });
});

describe('badge et démarrage automatique', () => {
  beforeEach(() => {
    vi.resetModules();
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  });

  it('setBadgeCount appelle set_badge_count avec un entier >= 0', async () => {
    await import('./tauriBridge');
    window.backspace!.setBadgeCount(7);
    expect(invoke).toHaveBeenLastCalledWith('set_badge_count', { count: 7 });
    window.backspace!.setBadgeCount(-3);
    expect(invoke).toHaveBeenLastCalledWith('set_badge_count', { count: 0 });
    window.backspace!.setBadgeCount(Number.NaN);
    expect(invoke).toHaveBeenLastCalledWith('set_badge_count', { count: 0 });
  });

  it('setBadgeCount ignore un échec Rust', async () => {
    await import('./tauriBridge');
    invoke.mockRejectedValue('nope');
    expect(() => window.backspace!.setBadgeCount(1)).not.toThrow();
  });

  it('getAutoLaunchSettings lit autostart_is_enabled (false si la commande échoue)', async () => {
    await import('./tauriBridge');
    invoke.mockResolvedValue(true);
    await expect(window.backspace!.getAutoLaunchSettings()).resolves.toEqual({ openAtLogin: true, startMinimized: false });
    expect(invoke).toHaveBeenCalledWith('autostart_is_enabled');
    invoke.mockRejectedValue('x');
    await expect(window.backspace!.getAutoLaunchSettings()).resolves.toEqual({ openAtLogin: false, startMinimized: false });
  });

  it('setAutoLaunchSettings appelle autostart_set_enabled puis relit l\'état réel', async () => {
    await import('./tauriBridge');
    invoke.mockImplementation(async (cmd: string) => (cmd === 'autostart_is_enabled' ? true : undefined));
    const r = await window.backspace!.setAutoLaunchSettings({ openAtLogin: true });
    expect(invoke).toHaveBeenCalledWith('autostart_set_enabled', { enabled: true });
    expect(r).toEqual({ openAtLogin: true, startMinimized: false });
    invoke.mockClear();
    await window.backspace!.setAutoLaunchSettings({ startMinimized: true });
    expect(invoke).not.toHaveBeenCalledWith('autostart_set_enabled', expect.anything());
  });

  it('setAutoLaunchSettings propage l\'échec Rust (le panneau le journalise)', async () => {
    await import('./tauriBridge');
    invoke.mockRejectedValue('Impossible de modifier le démarrage automatique');
    await expect(window.backspace!.setAutoLaunchSettings({ openAtLogin: true })).rejects.toBeDefined();
  });
});

describe('changement d\'instance (recoveryAction)', () => {
  beforeEach(() => {
    vi.resetModules();
    delete (window as { backspace?: unknown }).backspace;
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    sessionStorage.clear();
  });

  it("'change-instance' pose le drapeau de session et recharge ; les autres actions ne font rien", async () => {
    const reload = vi.fn();
    Object.defineProperty(window, 'location', { value: { ...window.location, reload }, writable: true });
    const { CHANGE_INSTANCE_FLAG } = await import('./tauriBridge');
    window.backspace!.recoveryAction('reload');
    expect(reload).not.toHaveBeenCalled();
    expect(sessionStorage.getItem(CHANGE_INSTANCE_FLAG)).toBeNull();
    window.backspace!.recoveryAction('change-instance');
    expect(sessionStorage.getItem(CHANGE_INSTANCE_FLAG)).toBe('1');
    expect(reload).toHaveBeenCalledOnce();
  });
});
