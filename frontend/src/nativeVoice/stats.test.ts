import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Track } from 'livekit-client';
import { useTrackStats } from '../hooks/useTrackStats';
import type { EngineEvent, EngineLink } from './engine';
import { NativeRoom } from './room';
import type { EngineReport } from './stats';

vi.mock('../audio/AudioManager', () => ({ AudioManager: { getInstance: () => ({ setNativeCall: vi.fn(), reportNativeLevel: vi.fn() }) } }));
const active = vi.hoisted(() => ({ room: null as unknown }));
vi.mock('../hooks/useLiveKit', () => ({ getActiveRoom: () => active.room }));

/** Deux connexions, dont les identifiants se répètent comme dans libwebrtc. */
const reports = (n: number): EngineReport[][] => [
  [
    { id: 'T', type: 'transport', selectedCandidatePairId: 'P' },
    { id: 'P', type: 'candidate-pair', remoteCandidateId: 'R', currentRoundTripTime: 0.012 },
    { id: 'R', type: 'remote-candidate', address: '192.0.2.1', protocol: 'udp', candidateType: 'host' },
    { id: 'C', type: 'codec', mimeType: 'video/VP8' },
    { id: 'A', type: 'codec', mimeType: 'audio/opus' },
    { id: 'O1', type: 'outbound-rtp', track: { mic: true }, ssrc: 1, kind: 'audio', codecId: 'A', bytesSent: 8000 * n },
    {
      id: 'O2', type: 'outbound-rtp', track: { capture: 1 }, ssrc: 2, kind: 'video', codecId: 'C', bytesSent: 500_000 * n,
      framesEncoded: 60 * n, frameWidth: 1920, frameHeight: 1080, encoderImplementation: 'libvpx',
    },
  ],
  [
    { id: 'C', type: 'codec', mimeType: 'video/VP9' },
    {
      id: 'I', type: 'inbound-rtp', track: { sid: 'TR_v' }, ssrc: 3, kind: 'video', codecId: 'C', bytesReceived: 250_000 * n,
      framesDecoded: 30 * n, frameWidth: 1280, frameHeight: 720, packetsReceived: 99 * n, packetsLost: n, jitter: 0.003,
    },
  ],
];

describe('mesures du moteur natif', () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'performance'] }));
  afterEach(() => vi.useRealTimers());

  it('alimente le panneau de connexion comme une connexion WebRTC', async () => {
    let n = 0;
    let emit: (e: EngineEvent) => void = () => {};
    const link = {
      alive: true,
      request: async (op: string) => {
        if (op === 'connect') return { identity: 'moi:Moi', sid: 'PA', name: '' };
        if (op === 'screen') return { capture: 1, width: 1920, height: 1080 };
        return op === 'stats' ? reports(++n) : null;
      },
      send: vi.fn(),
      on: (l: (e: EngineEvent) => void) => { emit = l; return () => {}; },
    } as unknown as EngineLink;
    const room = new NativeRoom(link);
    active.room = room;
    await room.connect('wss://exemple', 'jeton');
    const stream = await room.openScreen({ width: 1920, height: 1080, frameRate: 60 });
    await room.localParticipant.publishTrack(stream.getVideoTracks()[0]!, { source: Track.Source.ScreenShare });
    emit({ ev: 'room', participants: [{ identity: 'a:Alice', sid: 'PA_a', name: '', tracks: [
      { sid: 'TR_v', name: '', source: 'camera', audio: false, muted: false, subscribed: true, width: 1280, height: 720 },
    ] }] });

    const { result } = renderHook(() => useTrackStats(true));
    await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
    await act(async () => { vi.advanceTimersByTime(2000); await new Promise((r) => setTimeout(r, 20)); });

    const stats = result.current!;
    expect(stats.network).toMatchObject({ ping: 12, serverAddress: '192.0.2.1', protocol: 'udp', packetLoss: 1 });
    expect(stats.audioTracks).toMatchObject([{ direction: 'send', source: 'microphone', codec: 'opus', bitrate: 32 }]);
    expect(stats.videoTracks).toMatchObject([
      { direction: 'send', source: 'screen_share', codec: 'VP8', encoderImpl: 'libvpx', bitrate: 2000, fps: 30, width: 1920 },
      { direction: 'recv', source: 'camera', participantName: 'Alice', codec: 'VP9', bitrate: 1000, fps: 15, packetLoss: 1 },
    ]);
  });
});
