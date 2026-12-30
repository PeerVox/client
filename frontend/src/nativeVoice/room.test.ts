import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ConnectionState, RoomEvent, Track } from 'livekit-client';
import type { EngineEvent, EngineLink, EngineParticipant, EngineTrack } from './engine';
import { createStream, isNativeTrack } from './media';
import { NativeRoom } from './room';

const audio = vi.hoisted(() => ({ setNativeCall: vi.fn(), reportNativeLevel: vi.fn() }));
vi.mock('../audio/AudioManager', () => ({ AudioManager: { getInstance: () => audio } }));

/** Moteur factice : note les requêtes, répond d'après `answers`, émet à la demande. */
function fakeEngine() {
  const listeners = new Set<(e: EngineEvent) => void>();
  const calls: Array<{ op: string } & Record<string, unknown>> = [];
  const answers: Record<string, unknown> = { connect: { identity: 'moi:Moi', sid: 'PA_moi', name: 'salon' } };
  let captures = 0;
  const link = {
    alive: true,
    request: vi.fn(async (op: string, fields: Record<string, unknown> = {}) => {
      calls.push({ op, ...fields });
      const answer = answers[op];
      if (answer instanceof Error) throw answer;
      if (op === 'camera' || op === 'screen') return answer ?? { capture: ++captures, width: 1280, height: 720 };
      return answer ?? null;
    }),
    send: vi.fn((op: string, fields: Record<string, unknown>) => { calls.push({ op, ...fields }); }),
    on: (l: (e: EngineEvent) => void) => { listeners.add(l); return () => listeners.delete(l); },
    openSlot: vi.fn(() => 1),
    closeSlot: vi.fn(),
  };
  return {
    link: link as unknown as EngineLink,
    calls,
    answers,
    emit: (e: EngineEvent) => [...listeners].forEach((l) => l(e)),
    ops: (op: string) => calls.filter((c) => c.op === op),
  };
}

const track = (sid: string, source: string, more: Partial<EngineTrack> = {}): EngineTrack => ({
  sid, name: '', source, audio: source === 'microphone', muted: false, subscribed: false, width: 0, height: 0, ...more,
});
const alice = (...tracks: EngineTrack[]): EngineParticipant => ({ identity: 'a:Alice', sid: 'PA_a', name: '', tracks });

const EVENTS = [
  RoomEvent.ParticipantConnected, RoomEvent.ParticipantDisconnected, RoomEvent.TrackPublished, RoomEvent.TrackUnpublished,
  RoomEvent.TrackSubscribed, RoomEvent.TrackUnsubscribed, RoomEvent.TrackMuted, RoomEvent.TrackUnmuted,
  RoomEvent.LocalTrackPublished, RoomEvent.LocalTrackUnpublished, RoomEvent.ConnectionStateChanged, RoomEvent.Disconnected,
];

describe('NativeRoom', () => {
  let engine: ReturnType<typeof fakeEngine>;
  let room: NativeRoom;
  let seen: string[];

  beforeEach(async () => {
    vi.clearAllMocks();
    engine = fakeEngine();
    room = new NativeRoom(engine.link);
    seen = [];
    for (const event of EVENTS) room.on(event, () => seen.push(event));
    await room.connect('wss://exemple', 'jeton');
    seen = [];
  });
  afterEach(() => room.disconnect());

  it('envoie les réglages de son avant de rejoindre, et laisse le micro au moteur', () => {
    expect(engine.calls.map((c) => c.op)).toEqual(['audio', 'connect']);
    expect(audio.setNativeCall).toHaveBeenCalledWith(true);
    expect(room.state).toBe(ConnectionState.Connected);
    expect(room.localParticipant.identity).toBe('moi:Moi');
  });

  it('déduit les événements des différences entre deux états', () => {
    engine.emit({ ev: 'room', participants: [alice(track('TR_m', 'microphone'))] });
    expect(seen).toEqual([RoomEvent.ParticipantConnected, RoomEvent.TrackPublished]);
    const publication = room.remoteParticipants.get('a:Alice')!.getTrackPublication(Track.Source.Microphone)!;
    publication.setSubscribed(true);
    expect(engine.ops('subscribe')).toEqual([{ op: 'subscribe', sid: 'TR_m', on: true }]);
    expect(publication.isSubscribed).toBe(false);

    seen = [];
    engine.emit({ ev: 'room', participants: [alice(track('TR_m', 'microphone', { subscribed: true }))] });
    engine.emit({ ev: 'room', participants: [alice(track('TR_m', 'microphone', { subscribed: true }))] });
    engine.emit({ ev: 'room', participants: [alice(track('TR_m', 'microphone', { subscribed: true, muted: true }))] });
    expect(seen).toEqual([RoomEvent.TrackSubscribed, RoomEvent.TrackMuted]);
    expect(publication.track!.mediaStreamTrack.readyState).toBe('live');

    seen = [];
    engine.emit({ ev: 'room', participants: [] });
    expect(seen).toEqual([RoomEvent.TrackUnsubscribed, RoomEvent.TrackUnpublished, RoomEvent.ParticipantDisconnected]);
  });

  it('publie un partage choisi, puis le retire si le bureau l’arrête', async () => {
    const stream = await room.openScreen({ width: 1920, height: 1080, frameRate: 60 });
    const video = stream.getVideoTracks()[0]!;
    await room.localParticipant.publishTrack(video, {
      source: Track.Source.ScreenShare, screenShareEncoding: { maxBitrate: 8_000_000, maxFramerate: 60 },
    });
    expect(engine.ops('publish')).toEqual([
      { op: 'publish', capture: 1, source: 'screen_share', name: '', bitrate: 8_000_000, fps: 60 },
    ]);
    const ended = vi.fn();
    video.addEventListener('ended', ended);
    engine.emit({ ev: 'ended', capture: 1 });
    expect(ended).toHaveBeenCalledOnce();
    expect(seen).toEqual([RoomEvent.LocalTrackPublished, RoomEvent.LocalTrackUnpublished]);
    expect(room.localParticipant.getTrackPublications()).toEqual([]);
  });

  it('présente un choix d’écran annulé comme getDisplayMedia', async () => {
    engine.answers.screen = new Error('annulé');
    await expect(room.openScreen({ width: 0, height: 0, frameRate: 30 })).rejects.toMatchObject({ name: 'NotAllowedError' });
  });

  it('met la caméra en pause, la reprend et la coupe', async () => {
    const publication = (await room.localParticipant.setCameraEnabled(true, {}, { name: 'camera' }))!;
    expect(room.localParticipant.isCameraEnabled).toBe(true);
    await publication.mute();
    expect(room.localParticipant.isCameraEnabled).toBe(false);
    await publication.unmute();
    expect(engine.ops('mute').map((c) => c.on)).toEqual([true, false]);
    await room.localParticipant.unpublishTrack(publication.track!);
    expect(engine.ops('stop')).toHaveLength(1);
    expect(seen).toEqual([
      RoomEvent.LocalTrackPublished, RoomEvent.TrackMuted, RoomEvent.TrackUnmuted, RoomEvent.LocalTrackUnpublished,
    ]);
  });

  it('ferme la caméra ouverte si sa publication échoue', async () => {
    engine.answers.publish = new Error('refusé');
    await expect(room.localParticipant.setCameraEnabled(true)).rejects.toThrow('refusé');
    expect(engine.ops('stop')).toHaveLength(1);
  });

  it('change de caméra sans changer de publication', async () => {
    const publication = (await room.localParticipant.setCameraEnabled(true, {}, { name: 'camera' }))!;
    const restarted = vi.fn();
    publication.track!.on('restarted', restarted);
    await room.switchActiveDevice('videoinput', 'autre');
    expect(restarted).toHaveBeenCalledOnce();
    expect(engine.ops('stop')).toEqual([{ op: 'stop', capture: 1 }]);
    expect(engine.ops('publish').map((c) => c.capture)).toEqual([1, 2]);
    expect(room.localParticipant.getTrackPublication(Track.Source.Camera)).toBe(publication);
  });

  it('redemande après une reconnexion les pistes que le moteur a perdues', () => {
    engine.emit({ ev: 'room', participants: [alice(track('TR_c', 'camera'))] });
    room.remoteParticipants.get('a:Alice')!.getTrackPublications()[0]!.setSubscribed(true);
    engine.emit({ ev: 'state', state: 'reconnecting' });
    expect(room.state).toBe(ConnectionState.Reconnecting);
    engine.emit({ ev: 'state', state: 'connected' });
    expect(room.state).toBe(ConnectionState.Connected);
    expect(engine.ops('subscribe')).toHaveLength(2);
  });

  it('rapporte la mort du moteur comme une coupure, sans raison', async () => {
    const reasons: unknown[] = [];
    room.on(RoomEvent.Disconnected, (reason) => reasons.push(reason));
    engine.emit({ ev: 'closed' });
    expect(reasons).toEqual([undefined]);
    expect(room.state).toBe(ConnectionState.Disconnected);
    expect(audio.setNativeCall).toHaveBeenLastCalledWith(false);
  });

  it('transporte les messages binaires dans les deux sens', async () => {
    engine.emit({ ev: 'room', participants: [alice()] });
    const got: Array<[number[], string | undefined]> = [];
    room.on(RoomEvent.DataReceived, (payload: Uint8Array, from) => got.push([[...payload], from?.identity]));
    engine.emit({ ev: 'data', identity: 'a:Alice', payload: btoa('\u0000\u00ff') });
    await room.localParticipant.publishData(new Uint8Array([0, 255]), { reliable: true });
    expect(got).toEqual([[[0, 255], 'a:Alice']]);
    expect(engine.ops('data')).toEqual([{ op: 'data', payload: btoa('\u0000\u00ff'), reliable: true }]);
  });

  it('rejette l’échec de connexion et rend le micro', async () => {
    const other = fakeEngine();
    other.answers.connect = new Error('refus');
    const failing = new NativeRoom(other.link);
    await expect(failing.connect('wss://exemple', 'jeton')).rejects.toThrow('refus');
    expect(failing.state).toBe(ConnectionState.Disconnected);
    expect(audio.setNativeCall).toHaveBeenLastCalledWith(false);
  });

  it('ne rejoint pas le salon si on le quitte pendant la préparation du son', async () => {
    const other = fakeEngine();
    let ready!: () => void;
    other.answers.audio = new Promise<void>((resolve) => { ready = resolve; });
    const leaving = new NativeRoom(other.link);
    const joining = leaving.connect('wss://exemple', 'jeton');
    await vi.waitFor(() => expect(other.ops('audio')).toHaveLength(1));
    await leaving.disconnect();
    ready();
    await expect(joining).rejects.toThrow('cancelled');
    expect(other.ops('connect')).toEqual([]);
    expect(leaving.state).toBe(ConnectionState.Disconnected);
    expect(audio.setNativeCall).toHaveBeenLastCalledWith(false);
  });

  it('ne signale la qualité de connexion qu’à son changement, comme livekit-client', () => {
    const qualities: string[] = [];
    room.on(RoomEvent.ConnectionQualityChanged, (quality: string) => qualities.push(quality));
    engine.emit({ ev: 'room', participants: [alice()] });
    for (const quality of ['good', 'good', 'poor', 'poor', 'good']) {
      engine.emit({ ev: 'quality', identity: 'a:Alice', quality });
    }
    engine.emit({ ev: 'quality', identity: 'moi:Moi', quality: 'excellent' });
    engine.emit({ ev: 'quality', identity: 'moi:Moi', quality: 'excellent' });
    expect(qualities).toEqual(['good', 'poor', 'good', 'excellent']);
  });

  it('remplace la vidéo par un canvas de même apparence, puis la rend', async () => {
    const publication = (await room.localParticipant.setCameraEnabled(true))!;
    const box = document.createElement('div');
    const video = box.appendChild(document.createElement('video'));
    video.className = 'w-full object-cover';
    publication.track!.attach(video);
    expect(box.querySelector('canvas')!.className).toBe('w-full object-cover');
    expect(video.style.display).toBe('none');
    publication.track!.detach(video);
    expect(box.querySelector('canvas')).toBeNull();
    expect(video.style.display).toBe('');
  });

  it('ne construit un vrai MediaStream que sans piste du moteur', async () => {
    const stream = await room.openScreen({ width: 0, height: 0, frameRate: 30 });
    const video = stream.getVideoTracks()[0]!;
    expect(isNativeTrack(video)).toBe(true);
    expect(createStream([video]).getTracks()).toEqual([video]);
    expect(stream.getAudioTracks()).toEqual([]);
  });
});
