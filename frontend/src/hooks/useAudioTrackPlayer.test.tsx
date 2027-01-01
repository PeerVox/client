import { act, render, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useAudioTrackPlayer } from './useAudioTrackPlayer';

interface FakeParam {
  value: number;
  setValueAtTime: ReturnType<typeof vi.fn>;
  setTargetAtTime: ReturnType<typeof vi.fn>;
}

interface FakeNode {
  connect: ReturnType<typeof vi.fn>;
  disconnect: ReturnType<typeof vi.fn>;
  gain?: FakeParam;
}

function makeFakeParam(value: number): FakeParam {
  return { value, setValueAtTime: vi.fn(), setTargetAtTime: vi.fn() };
}

function makeFakeContext() {
  const node = (): FakeNode => ({ connect: vi.fn(), disconnect: vi.fn() });
  return {
    currentTime: 0,
    createMediaStreamSource: vi.fn(() => node()),
    createGain: vi.fn(() => ({ ...node(), gain: makeFakeParam(1) })),
  };
}

const mocks = vi.hoisted(() => ({
  voiceCtx: makeFakeContext(),
  streamCtx: makeFakeContext(),
  voiceMaster: { connect: vi.fn(), disconnect: vi.fn() },
  streamMaster: { connect: vi.fn(), disconnect: vi.fn() },
  ensureContext: vi.fn(),
  ensureStreamContext: vi.fn(),
  getMasterOutput: vi.fn(),
  getStreamMasterOutput: vi.fn(),
  resumeStreamContext: vi.fn(),
}));

vi.mock('../audio/AudioManager', () => ({
  AudioManager: {
    getInstance: () => ({
      ensureContext: mocks.ensureContext,
      ensureStreamContext: mocks.ensureStreamContext,
      getMasterOutput: mocks.getMasterOutput,
      getStreamMasterOutput: mocks.getStreamMasterOutput,
      resumeStreamContext: mocks.resumeStreamContext,
    }),
  },
}));

// Ces tests portent sur le chemin Web Audio ; jsdom sous Linux serait pris pour WebKitGTK.
vi.mock('../utils/webkitGtk', () => ({ isWebKitGtk: () => false }));

const platform = vi.hoisted(() => ({ mobileShell: false }));
vi.mock('../platform/platform', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../platform/platform')>()),
  isTauriShell: () => platform.mobileShell,
  isMobileOs: () => platform.mobileShell,
  isMobileApp: () => platform.mobileShell,
}));

const fakeTrack = {} as MediaStreamTrack;

beforeEach(() => {
  vi.clearAllMocks();
  platform.mobileShell = false;
  mocks.ensureContext.mockReturnValue(mocks.voiceCtx);
  mocks.ensureStreamContext.mockReturnValue(mocks.streamCtx);
  mocks.getMasterOutput.mockReturnValue(mocks.voiceMaster);
  mocks.getStreamMasterOutput.mockReturnValue(mocks.streamMaster);
  mocks.resumeStreamContext.mockResolvedValue(undefined);
  vi.stubGlobal('MediaStream', class {
    constructor(public tracks: unknown[]) {}
  });
});

describe('useAudioTrackPlayer bus routing', () => {
  it('routes stream tracks through the stream context and stream master output', () => {
    renderHook(() => useAudioTrackPlayer({ track: fakeTrack, volume: 1, muted: false, bus: 'stream' }));

    expect(mocks.ensureStreamContext).toHaveBeenCalled();
    expect(mocks.ensureContext).not.toHaveBeenCalled();
    expect(mocks.streamCtx.createMediaStreamSource).toHaveBeenCalledTimes(1);
    expect(mocks.streamCtx.createGain).toHaveBeenCalledTimes(1);
    const gain = mocks.streamCtx.createGain.mock.results[0].value as FakeNode;
    expect(gain.connect).toHaveBeenCalledWith(mocks.streamMaster);
    expect(mocks.getStreamMasterOutput).toHaveBeenCalled();
    expect(mocks.getMasterOutput).not.toHaveBeenCalled();
  });

  it('routes voice tracks through the voice context and voice master output by default', () => {
    renderHook(() => useAudioTrackPlayer({ track: fakeTrack, volume: 1, muted: false }));

    expect(mocks.ensureContext).toHaveBeenCalled();
    expect(mocks.ensureStreamContext).not.toHaveBeenCalled();
    const gain = mocks.voiceCtx.createGain.mock.results[0].value as FakeNode;
    expect(gain.connect).toHaveBeenCalledWith(mocks.voiceMaster);
    expect(mocks.getMasterOutput).toHaveBeenCalled();
    expect(mocks.getStreamMasterOutput).not.toHaveBeenCalled();
  });

  it('resumes the stream context when unmuting a stream track', () => {
    const { rerender } = renderHook(
      ({ muted }: { muted: boolean }) => useAudioTrackPlayer({ track: fakeTrack, volume: 1, muted, bus: 'stream' }),
      { initialProps: { muted: true } },
    );
    mocks.resumeStreamContext.mockClear();

    act(() => rerender({ muted: false }));

    expect(mocks.resumeStreamContext).toHaveBeenCalledTimes(1);
  });

  it('does not resume the stream context while a stream track stays muted', () => {
    const { rerender } = renderHook(
      ({ volume }: { volume: number }) => useAudioTrackPlayer({ track: fakeTrack, volume, muted: true, bus: 'stream' }),
      { initialProps: { volume: 1 } },
    );
    mocks.resumeStreamContext.mockClear();

    act(() => rerender({ volume: 0.5 }));

    expect(mocks.resumeStreamContext).not.toHaveBeenCalled();
  });
});

describe('useAudioTrackPlayer in the mobile Tauri shell', () => {
  function Player(props: { volume: number; muted: boolean }) {
    const ref = useAudioTrackPlayer({ track: fakeTrack, ...props });
    return <audio ref={ref} data-testid="player" />;
  }

  it('plays through the <audio> element, without Web Audio', () => {
    platform.mobileShell = true;
    const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    const { getByTestId, rerender } = render(<Player volume={0.8} muted={false} />);
    const element = getByTestId('player') as HTMLAudioElement;

    expect(play).toHaveBeenCalled();
    expect(element.muted).toBe(false);
    expect(element.volume).toBeCloseTo(0.8);
    expect(mocks.ensureContext).not.toHaveBeenCalled();
    expect(mocks.voiceCtx.createMediaStreamSource).not.toHaveBeenCalled();

    rerender(<Player volume={2} muted />);
    expect(element.muted).toBe(true);
    expect(element.volume).toBe(1);
    play.mockRestore();
  });
  it('retries a playback refused by autoplay on the next touch', async () => {
    platform.mobileShell = true;
    const play = vi.spyOn(HTMLMediaElement.prototype, 'play')
      .mockRejectedValueOnce(new DOMException('autoplay', 'NotAllowedError'))
      .mockResolvedValue(undefined);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    render(<Player volume={1} muted={false} />);
    await act(async () => {});
    expect(play).toHaveBeenCalledTimes(1);

    document.body.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    expect(play).toHaveBeenCalledTimes(2);
    document.body.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    expect(play).toHaveBeenCalledTimes(2);
    play.mockRestore();
    warn.mockRestore();
  });
});
