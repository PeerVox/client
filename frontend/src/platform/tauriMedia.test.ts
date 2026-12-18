// Chemin média sous le shell Tauri (bridge installé), sans WebView réelle :
// getUserMedia / getDisplayMedia sont simulés. Vérifie que le frontend upstream,
// qui croit tourner sous Electron (window.backspace défini), retombe bien sur le
// sélecteur natif de la WebView et n'attend aucune API Electron absente.
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));
vi.mock('../utils/hwOverdrive', () => ({ activate: vi.fn(), deactivate: vi.fn() }));
vi.mock('../utils/livekitInternals', () => ({ getPublisherPC: vi.fn(), getMediaStreamTrack: vi.fn() }));
vi.mock('../audio/AudioManager', () => ({
  AudioManager: { getInstance: () => ({ setInputVolume: vi.fn(), setOutputDevice: vi.fn(), setVolume: vi.fn() }) },
}));

function fakeStream() {
  const video = { kind: 'video', readyState: 'live', contentHint: '', stop: vi.fn() };
  const stream = {
    getVideoTracks: () => [video],
    getAudioTracks: () => [],
    getTracks: () => [video],
    addTrack: vi.fn(),
  };
  return stream as unknown as MediaStream;
}

function stubMediaDevices(devices: Partial<MediaDevices>) {
  Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value: devices });
}

beforeAll(async () => {
  (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  await import('./tauriBridge');
});

beforeEach(() => stubMediaDevices({}));

describe('bridge Tauri : API média Electron absentes (repli WebView)', () => {
  it("n'expose aucune API de sélection / audio système propre à Electron", () => {
    const api = window.backspace!;
    expect(api).toBeDefined();
    for (const name of [
      'getScreenSources', 'preselectScreenSource', 'getScreenSharePickerMode',
      'setScreenShareAudioPreference', 'getSystemAudioCapability', 'startSystemAudio', 'stopSystemAudio',
    ] as const) {
      expect(api[name], name).toBeUndefined();
    }
  });

  it('pas de raccourcis globaux : syncKeybinds renvoie false (repli sur les raccourcis dans la fenêtre)', async () => {
    await expect(window.backspace!.syncKeybinds([])).resolves.toBe(false);
  });

  it("pas d'audio système exclu de l'application ni d'ajout d'audio différé", async () => {
    const { acquireAppExcludedSystemAudio } = await import('../utils/systemAudioSource');
    const { canAddScreenShareAudioLater } = await import('../utils/screenShare');
    await expect(acquireAppExcludedSystemAudio()).resolves.toBeNull();
    expect(canAddScreenShareAudioLater('screen:0:0', 'app')).toBe(false);
  });
});

describe('getDisplayMedia (sélecteur natif de la WebView)', () => {
  it('capte via getDisplayMedia, sans passer par une API Electron', async () => {
    const getDisplayMedia = vi.fn(async () => fakeStream());
    stubMediaDevices({ getDisplayMedia } as unknown as MediaDevices);
    const { stageScreenCapture, isScreenCaptureSupported } = await import('../utils/screenShare');
    expect(isScreenCaptureSupported()).toBe(true);
    const stream = await stageScreenCapture();
    expect(getDisplayMedia).toHaveBeenCalledOnce();
    expect(stream.getVideoTracks()).toHaveLength(1);
  });

  it('WebView sans getDisplayMedia : NotSupportedError, pas de capture', async () => {
    const { stageScreenCapture, isScreenCaptureSupported } = await import('../utils/screenShare');
    expect(isScreenCaptureSupported()).toBe(false);
    await expect(stageScreenCapture()).rejects.toMatchObject({ name: 'NotSupportedError' });
  });

  it("annulation du sélecteur (NotAllowedError / AbortError) = annulation, pas une panne", async () => {
    const { isCaptureCancellation } = await import('../utils/screenShare');
    for (const name of ['NotAllowedError', 'AbortError']) {
      const e = new Error('x');
      e.name = name;
      expect(isCaptureCancellation(e)).toBe(true);
    }
    expect(isCaptureCancellation(new Error('boom'))).toBe(false);
  });

  it('refus de permission : stageScreenCapture propage NotAllowedError', async () => {
    const denied = Object.assign(new Error('denied'), { name: 'NotAllowedError' });
    stubMediaDevices({ getDisplayMedia: vi.fn().mockRejectedValue(denied) } as unknown as MediaDevices);
    const { stageScreenCapture } = await import('../utils/screenShare');
    await expect(stageScreenCapture()).rejects.toBe(denied);
  });
});

describe('plate-forme annoncée par le bridge (consignes de déblocage des permissions)', () => {
  it('platform dérive du user-agent', () => {
    expect(['win32', 'darwin', 'linux']).toContain(window.backspace!.platform);
  });
});
