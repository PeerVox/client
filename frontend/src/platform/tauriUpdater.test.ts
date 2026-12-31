import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
const relaunch = vi.fn();
let downloadListener: ((e: { payload: unknown }) => void) | null = null;
const unlisten = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_name: string, cb: (e: { payload: unknown }) => void) => {
    downloadListener = cb;
    return unlisten;
  }),
}));
const voiceState = { voiceConnectionStatus: 'disconnected' };
vi.mock('../stores/voiceStore', () => ({
  useVoiceStore: { getState: () => voiceState },
  hasVoiceSession: (s: { voiceConnectionStatus: string }) => s.voiceConnectionStatus !== 'disconnected',
}));
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: () => relaunch() }));

async function load() {
  vi.resetModules();
  const updater = await import('./tauriUpdater');
  return { updater };
}

describe('tauriUpdater', () => {
  beforeEach(() => {
    invoke.mockReset();
    relaunch.mockReset();
    unlisten.mockReset();
    downloadListener = null;
    localStorage.clear();
    voiceState.voiceConnectionStatus = 'disconnected';
  });

  it('canal : lecture normalisée et écriture par les commandes Rust', async () => {
    const { updater } = await load();
    invoke.mockResolvedValueOnce('preview').mockResolvedValueOnce('inconnu').mockResolvedValueOnce(undefined);
    expect(await updater.getChannel()).toBe('preview');
    expect(await updater.getChannel()).toBe('stable');
    await updater.setChannel('preview');
    expect(invoke).toHaveBeenLastCalledWith('update_set_channel', { channel: 'preview' });
  });

  it('vérification : mise à jour trouvée → instantané « ready » et rid', async () => {
    const { updater } = await load();
    invoke.mockResolvedValue({ rid: 7, currentVersion: '1.0.0', version: '1.1.0', body: 'notes' });
    const result = await updater.checkForUpdates('stable');
    expect(invoke).toHaveBeenCalledWith('update_check', { channel: 'stable' });
    expect(result).toMatchObject({ rid: 7, available: true, version: '1.1.0', currentVersion: '1.0.0' });
    expect(updater.getSnapshot().status).toEqual({ phase: 'ready', version: '1.1.0' });
  });

  it('vérification : à jour → « up-to-date » ; sans canal, le canal enregistré est utilisé', async () => {
    const { updater } = await load();
    invoke.mockImplementation(async (cmd: string) =>
      cmd === 'update_get_channel' ? 'preview' : { rid: null, currentVersion: '1.0.0', version: null });
    const result = await updater.checkForUpdates();
    expect(invoke).toHaveBeenCalledWith('update_check', { channel: 'preview' });
    expect(result.available).toBe(false);
    expect(updater.getSnapshot().status.phase).toBe('up-to-date');
  });

  it('vérification : échec → « failed » sans version, erreur relancée', async () => {
    const { updater } = await load();
    invoke.mockRejectedValue('endpoint de mise à jour non configuré');
    await expect(updater.checkForUpdates('stable')).rejects.toBe('endpoint de mise à jour non configuré');
    expect(updater.getSnapshot().status).toMatchObject({ phase: 'failed', version: null });
  });

  it('installation refusée en session vocale : rien n\'est téléchargé ni relancé', async () => {
    const { updater } = await load();
    invoke.mockResolvedValue({ rid: 3, currentVersion: '1.0.0', version: '1.1.0' });
    await updater.checkForUpdates('stable');
    voiceState.voiceConnectionStatus = 'connected';
    await expect(updater.installUpdate()).rejects.toThrow(/./);
    expect(invoke).not.toHaveBeenCalledWith('update_install', expect.anything());
    expect(relaunch).not.toHaveBeenCalled();
    expect(updater.getSnapshot().status.phase).toBe('ready');
  });

  it('installation : progression, update_install puis relance', async () => {
    const { updater } = await load();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'update_check') return { rid: 3, currentVersion: '1.0.0', version: '1.1.0' };
      if (cmd === 'update_install') {
        downloadListener?.({ payload: { event: 'Progress', data: { chunk: 50, total: 100 } } });
        expect(updater.getSnapshot().status).toMatchObject({ phase: 'downloading', percent: 50 });
        downloadListener?.({ payload: { event: 'Finished' } });
      }
      return undefined;
    });
    await updater.checkForUpdates('stable');
    await updater.installUpdate();
    expect(invoke).toHaveBeenCalledWith('update_install', { rid: 3 });
    expect(relaunch).toHaveBeenCalledTimes(1);
    expect(unlisten).toHaveBeenCalled();
  });

  it('installation en échec : « failed » avec la version, erreur relancée', async () => {
    const { updater } = await load();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'update_check') return { rid: 3, currentVersion: '1.0.0', version: '1.1.0' };
      throw new Error('signature invalide');
    });
    await updater.checkForUpdates('stable');
    await expect(updater.installUpdate()).rejects.toThrow('signature invalide');
    expect(updater.getSnapshot().status).toMatchObject({ phase: 'failed', version: '1.1.0' });
    expect(relaunch).not.toHaveBeenCalled();
  });

  it('abandon d\'une version : conservé et diffusé', async () => {
    const { updater } = await load();
    const seen = vi.fn();
    const stop = updater.subscribe(seen);
    updater.dismiss('1.1.0');
    expect(localStorage.getItem('backspace.update.dismissedVersion')).toBe('1.1.0');
    expect(updater.getSnapshot().dismissedVersion).toBe('1.1.0');
    expect(seen).toHaveBeenCalledTimes(1);
    stop();
  });

  it('vérifie seul 10 s après le démarrage puis toutes les 4 h, sans afficher les échecs', async () => {
    vi.useFakeTimers();
    try {
      const { updater } = await load();
      invoke.mockImplementation(async (cmd: string) =>
        cmd === 'update_get_channel' ? 'preview' : { rid: 7, currentVersion: '1.0.0-rc.1', version: '1.0.0' });
      const stop = updater.startAutoChecks();
      await vi.advanceTimersByTimeAsync(9_999);
      expect(invoke).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(1);
      expect(updater.getSnapshot().status).toEqual({ phase: 'ready', version: '1.0.0' });

      invoke.mockRejectedValue('hors ligne');
      await vi.advanceTimersByTimeAsync(4 * 60 * 60 * 1000);
      expect(updater.getSnapshot().status).toEqual({ phase: 'ready', version: '1.0.0' });

      stop();
      invoke.mockClear();
      await vi.advanceTimersByTimeAsync(8 * 60 * 60 * 1000);
      expect(invoke).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  describe('Android', () => {
    const ANDROID_UA = 'Mozilla/5.0 (Linux; Android 15; Pixel 8) AppleWebKit/537.36';
    beforeEach(() => {
      vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(ANDROID_UA);
    });

    it('« Plus tard » non retenu : la vérification suivante repropose la version', async () => {
      const { updater } = await load();
      invoke.mockResolvedValue({ rid: 3, currentVersion: '1.0.0', version: '1.1.0' });
      await updater.checkForUpdates('preview');
      updater.dismiss('1.1.0');
      expect(updater.getSnapshot().dismissedVersion).toBe('1.1.0');
      expect(localStorage.getItem('backspace.update.dismissedVersion')).toBeNull();
      await updater.checkForUpdates('preview');
      expect(updater.getSnapshot()).toMatchObject({ dismissedVersion: null, status: { phase: 'ready', version: '1.1.0' } });
    });

    it('installation : installeur ouvert sans relance, la mise à jour reste proposée', async () => {
      const { updater } = await load();
      invoke.mockImplementation(async (cmd: string) =>
        cmd === 'update_check' ? { rid: 3, currentVersion: '1.0.0', version: '1.1.0' } : undefined);
      await updater.checkForUpdates('preview');
      await updater.installUpdate();
      expect(invoke).toHaveBeenCalledWith('update_install', { rid: 3 });
      expect(relaunch).not.toHaveBeenCalled();
      expect(updater.getSnapshot().status).toEqual({ phase: 'ready', version: '1.1.0' });
      expect(unlisten).toHaveBeenCalled();
    });

    it('installation en échec : erreur relancée, nouvel essai possible', async () => {
      const { updater } = await load();
      invoke.mockImplementation(async (cmd: string) => {
        if (cmd === 'update_check') return { rid: 3, currentVersion: '1.0.0', version: '1.1.0' };
        throw new Error('signature de l\'APK invalide');
      });
      await updater.checkForUpdates('preview');
      await expect(updater.installUpdate()).rejects.toThrow('signature');
      expect(updater.getSnapshot().status).toEqual({ phase: 'ready', version: '1.1.0' });
    });
  });
});
