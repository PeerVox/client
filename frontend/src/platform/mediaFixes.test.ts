import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@sapphi-red/web-noise-suppressor', () => ({ RnnoiseWorkletNode: class {}, loadRnnoise: vi.fn() }));

describe('défaut « partager l\'audio »', () => {
  beforeEach(() => {
    delete (window as { backspace?: unknown }).backspace;
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });
  afterEach(() => {
    delete (window as { backspace?: unknown }).backspace;
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it('navigateur : oui', async () => {
    const { defaultShareAudio } = await import('./platform');
    expect(defaultShareAudio()).toBe(true);
  });
  it('Electron (window.backspace sans Tauri) : non', async () => {
    (window as Record<string, unknown>).backspace = { platform: 'win32' };
    const { defaultShareAudio } = await import('./platform');
    expect(defaultShareAudio()).toBe(false);
  });
  it('Tauri / Windows : oui ; Tauri / Linux ou macOS : non', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    const { defaultShareAudio } = await import('./platform');
    (window as Record<string, unknown>).backspace = { platform: 'win32' };
    expect(defaultShareAudio()).toBe(true);
    (window as Record<string, unknown>).backspace = { platform: 'linux' };
    expect(defaultShareAudio()).toBe(false);
    (window as Record<string, unknown>).backspace = { platform: 'darwin' };
    expect(defaultShareAudio()).toBe(false);
  });
});

describe('sons d\'interface : échec de décodage', () => {
  it('un son indécodable est mémorisé comme échec : un seul fetch, pas de rejouer en boucle', async () => {
    const fetchMock = vi.fn(async () => new Response(new ArrayBuffer(8)));
    vi.stubGlobal('fetch', fetchMock);
    const ctx = { decodeAudioData: vi.fn().mockRejectedValue(new DOMException('Unable to decode', 'EncodingError')) };
    vi.spyOn(console, 'error').mockImplementation(() => {});

    const { AudioManager } = await import('../audio/AudioManager');
    const am = AudioManager.getInstance();
    (am as unknown as { ctx: unknown }).ctx = ctx; // évite la création d'un vrai AudioContext (absent de jsdom)
    await expect(am.loadSound('message')).resolves.toBeNull();
    await expect(am.loadSound('message')).resolves.toBeNull();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    vi.unstubAllGlobals();
  });
});
