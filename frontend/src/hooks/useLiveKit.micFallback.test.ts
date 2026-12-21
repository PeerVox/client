import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Room, RoomEvent, DisconnectReason } from 'livekit-client';
import { useLiveKit } from './useLiveKit';
import { useVoiceStore } from '../stores/voiceStore';
import { useUIStore } from '../stores/uiStore';

const mocks = vi.hoisted(() => ({
  token: vi.fn(),
  connect: vi.fn(), disconnect: vi.fn(),
  audio: {
    releaseInputStream: vi.fn(), resumeContext: vi.fn(),
    setVoiceProcessing: vi.fn(), setRnnoiseEnabled: vi.fn(),
    setInputDevice: vi.fn(), setInputVolume: vi.fn(), setVoiceGate: vi.fn(),
    onResumed: vi.fn(() => vi.fn()), onInputTrackEnded: vi.fn(() => vi.fn()),
    getStreamGeneration: () => 1, getFreshTrack: () => null,
  },
  scheduleScreenShareOverdrive: vi.fn(),
  syncScreenShareAudio: vi.fn(),
  applyOverdrive: vi.fn(),
  channelOrigin: vi.fn<(channelId: string) => string>(() => ''),
}));
vi.mock('livekit-client', async importOriginal => {
  const sdk = await importOriginal<typeof import('livekit-client')>();
  return { ...sdk, Room: class extends sdk.Room {
    connect = mocks.connect;
    disconnect = mocks.disconnect;
  } };
});
vi.mock('../audio/AudioManager', () => ({ AudioManager: { getInstance: () => mocks.audio } }));
vi.mock('../audio/SpeakingDetector', () => ({
  SpeakingDetector: { getInstance: () => ({ clear: vi.fn(), syncTracks: vi.fn() }) },
}));
vi.mock('./useWebSocket', () => ({ wsSend: vi.fn() }));
vi.mock('../utils/voice', () => ({ broadcastVoiceStatus: vi.fn(), clearSpaceVoiceForDmCall: vi.fn() }));
vi.mock('../utils/hwOverdrive', () => ({ deactivate: vi.fn() }));
vi.mock('../utils/screenShare', async importOriginal => {
  const original = await importOriginal<typeof import('../utils/screenShare')>();
  return {
    ...original,
    scheduleScreenShareOverdrive: mocks.scheduleScreenShareOverdrive,
    syncScreenShareAudio: mocks.syncScreenShareAudio,
    applyOverdrive: mocks.applyOverdrive,
  };
});
vi.mock('../stores/spaceStore', () => ({
  getApiForOrigin: () => ({ livekit: { token: mocks.token, dmToken: mocks.token } }),
  getChannelOrigin: (channelId: string) => mocks.channelOrigin(channelId), getMyUserIdForOrigin: () => 'me',
  useSpaceStore: { getState: () => ({ channelToSpaceMap: new Map(), members: [], dmChannels: [] }) },
}));

function deviceError(name: string): Error {
  return Object.assign(new Error(`${name}: device unavailable`), { name });
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.token.mockResolvedValue({ token: 'test', url: 'wss://example.invalid' });
  mocks.audio.resumeContext.mockResolvedValue(undefined);
  mocks.audio.setRnnoiseEnabled.mockResolvedValue(undefined);
  mocks.audio.setInputDevice.mockResolvedValue(null);
  mocks.connect.mockResolvedValue(undefined);
  mocks.channelOrigin.mockReturnValue('');
  mocks.syncScreenShareAudio.mockResolvedValue(undefined);
  mocks.applyOverdrive.mockResolvedValue(true);
  mocks.disconnect.mockImplementation(async function (this: Room) {
    this.emit(RoomEvent.Disconnected, DisconnectReason.CLIENT_INITIATED);
  });
  useVoiceStore.setState({ ...useVoiceStore.getInitialState(), isMuted: false });
  useUIStore.setState({ toasts: [] });
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

describe('mic acquisition fallback', () => {
  it('switches to the system default when the selected device is absent', async () => {
    useVoiceStore.setState({ inputDeviceId: 'mic-1' });
    mocks.audio.setInputDevice.mockImplementation(async (deviceId: string) => {
      if (deviceId === 'mic-1') throw deviceError('NotFoundError');
    });
    const { result } = renderHook(() => useLiveKit());
    await act(async () => { await result.current.connect('channel'); });

    expect(mocks.audio.setInputDevice).toHaveBeenCalledWith('mic-1');
    expect(mocks.audio.setInputDevice).toHaveBeenCalledWith('default');
    expect(useVoiceStore.getState().inputDeviceId).toBe('default');
    const msgs = useUIStore.getState().toasts.map(t => t.message);
    expect(msgs).toContain('Microphone unavailable — switched to the system default.');
  });

  it('reports the mic as unavailable when the default itself fails', async () => {
    useVoiceStore.setState({ inputDeviceId: 'default' });
    mocks.audio.setInputDevice.mockRejectedValue(deviceError('NotFoundError'));
    const { result } = renderHook(() => useLiveKit());
    await act(async () => { await result.current.connect('channel'); });

    expect(mocks.audio.setInputDevice).toHaveBeenCalledTimes(1);
    expect(mocks.audio.setInputDevice).toHaveBeenCalledWith('default');
    const msgs = useUIStore.getState().toasts.map(t => t.message);
    expect(msgs).toContain('Microphone not available.');
    expect(msgs).not.toContain('Microphone unavailable — switched to the system default.');
  });

  it('keeps listener-mode on a denied permission instead of falling back', async () => {
    useVoiceStore.setState({ inputDeviceId: 'mic-1' });
    mocks.audio.setInputDevice.mockRejectedValue(deviceError('NotAllowedError'));
    const { result } = renderHook(() => useLiveKit());
    await act(async () => { await result.current.connect('channel'); });

    expect(useVoiceStore.getState().micPermissionDenied).toBe(true);
    expect(mocks.audio.setInputDevice).not.toHaveBeenCalledWith('default');
    const msgs = useUIStore.getState().toasts.map(t => t.message);
    expect(msgs.some(m => m.includes('Microphone access denied'))).toBe(true);
  });
});