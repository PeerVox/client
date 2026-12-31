import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn(() => Promise.reject(new Error('absent'))));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

vi.mock('../audio/AudioManager', () => ({
  AudioManager: { getInstance: () => ({ setNativeCall: () => {} }) },
}));

import { ensureNativeEngine, followAudioSettings } from './session';
import { useVoiceStore } from '../stores/voiceStore';
import type { EngineLink } from './engine';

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

describe('followAudioSettings', () => {
  it('enumerates devices once per push and coalesces a burst of changes', async () => {
    const enumerateDevices = vi.fn(async () => [
      { kind: 'audioinput', deviceId: 'mic', label: 'Micro USB' },
      { kind: 'audiooutput', deviceId: 'spk', label: 'Casque' },
    ] as MediaDeviceInfo[]);
    Object.defineProperty(navigator, 'mediaDevices', { value: { enumerateDevices }, configurable: true });
    useVoiceStore.setState({ inputDeviceId: 'mic', outputDeviceId: 'spk', inputVolume: 100 });
    const request = vi.fn(async () => ({}));
    const stop = await followAudioSettings({ request } as unknown as EngineLink);
    expect(enumerateDevices).toHaveBeenCalledTimes(1);
    expect(request).toHaveBeenCalledTimes(1);
    expect(request.mock.calls[0]).toMatchObject(['audio', { settings: { input: 'Micro USB', output: 'Casque' } }]);

    for (let volume = 90; volume >= 0; volume -= 10) useVoiceStore.setState({ inputVolume: volume });
    await vi.waitFor(() => expect(request).toHaveBeenCalledTimes(2));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(request).toHaveBeenCalledTimes(2);
    expect(request.mock.calls[1]).toMatchObject(['audio', { settings: { inputGain: 0 } }]);
    stop();
  });

  it('turns auto gain off in the engine while voice activation is on', async () => {
    Object.defineProperty(navigator, 'mediaDevices', { value: { enumerateDevices: async () => [] }, configurable: true });
    useVoiceStore.setState({ autoGainControl: true, voiceGateEnabled: false, voiceGateThresholdDb: -45 });
    const request = vi.fn(async () => ({}));
    const stop = await followAudioSettings({ request } as unknown as EngineLink);
    expect(request.mock.calls[0]).toMatchObject(['audio', { settings: { autoGainControl: true, gating: false } }]);

    useVoiceStore.setState({ voiceGateEnabled: true });
    await vi.waitFor(() => expect(request).toHaveBeenCalledTimes(2));
    expect(request.mock.calls[1]).toMatchObject(['audio', { settings: { autoGainControl: false, gating: true, thresholdDb: -45 } }]);
    stop();
  });
});
