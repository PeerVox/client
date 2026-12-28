import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('@sapphi-red/web-noise-suppressor', () => ({
  RnnoiseWorkletNode: class {}, loadRnnoise: vi.fn(),
}));
import { plainMicConstraints } from '../platform/platform';
import { AudioManager } from './AudioManager';

const w = window as unknown as Record<string, unknown>;

function shell(platform: string): void {
  w.peervox = { platform };
  w.__TAURI_INTERNALS__ = {};
}

afterEach(() => {
  AudioManager.getInstance().releaseInputStream();
  delete w.peervox;
  delete w.__TAURI_INTERNALS__;
  vi.unstubAllGlobals();
});

/** WebKit turns macOS voice processing on exactly when echo cancellation is asked for. */
describe('echo cancellation in the web view', () => {
  it.each([['darwin', false], ['win32', true]])('%s: %s', async (platform, expected) => {
    shell(platform);
    const track = { stop: vi.fn(), onended: null };
    const getUserMedia = vi.fn((_: MediaStreamConstraints) => Promise.resolve(
      { active: true, getTracks: () => [track] } as unknown as MediaStream,
    ));
    vi.stubGlobal('navigator', { userAgent: 'test', mediaDevices: { getUserMedia } });
    const am = AudioManager.getInstance();
    (am as unknown as { isInitialized: boolean }).isInitialized = true;
    await am.setInputDevice(`mic-${platform}`);
    expect((getUserMedia.mock.calls[0][0].audio as MediaTrackConstraints).echoCancellation).toBe(expected);
    expect(plainMicConstraints()).toEqual(expected ? true : { echoCancellation: false });
  });
});
