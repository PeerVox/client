import {
  ConnectionQuality,
  ConnectionState,
  DisconnectReason,
  RoomEvent,
  Track,
  type Room,
  type TrackPublishOptions,
  type VideoCaptureOptions,
} from 'livekit-client';
import { AudioManager } from '../audio/AudioManager';
import type { EngineEvent, EngineLink, EngineParticipant, EngineTrack } from './engine';
import { attachNative, createStream, isNativeTrack, NativeMediaTrack } from './media';
import { deviceLabel, followAudioSettings, setRemoteLevels } from './session';

/**
 * Le salon LiveKit tenu par le moteur natif, avec la partie de l'API de `livekit-client`
 * qu'emploie l'application (`asRoom`). Le moteur envoie l'état complet des participants à
 * chaque changement ; les événements LiveKit sont déduits des différences.
 */

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Listener = (...args: any[]) => void;

class Emitter {
  private listeners = new Map<string, Set<Listener>>();

  on(event: string, listener: Listener): this {
    const set = this.listeners.get(event) ?? new Set();
    this.listeners.set(event, set.add(listener));
    return this;
  }

  off(event: string, listener: Listener): this {
    this.listeners.get(event)?.delete(listener);
    return this;
  }

  once(event: string, listener: Listener): this {
    const once: Listener = (...args) => {
      this.off(event, once);
      listener(...args);
    };
    return this.on(event, once);
  }

  emit(event: string, ...args: unknown[]): void {
    for (const listener of [...(this.listeners.get(event) ?? [])]) {
      try {
        listener(...args);
      } catch (err) {
        console.error('[VOICE] room event handler failed', event, err);
      }
    }
  }
}

/** Piste au sens de LiveKit : s'attache aux éléments `<video>`. */
class NativeTrack extends Emitter {
  private views = new Map<HTMLElement, () => void>();
  readonly kind: Track.Kind;

  constructor(public mediaStreamTrack: MediaStreamTrack, readonly source: Track.Source, public sid: string) {
    super();
    this.kind = mediaStreamTrack.kind as Track.Kind;
  }

  attach(element: HTMLElement): HTMLElement {
    this.views.get(element)?.();
    if (isNativeTrack(this.mediaStreamTrack) && this.kind === Track.Kind.Video) {
      this.views.set(element, attachNative(this.mediaStreamTrack, element));
    }
    return element;
  }

  detach(element?: HTMLElement): HTMLElement[] {
    const elements = element ? [element] : [...this.views.keys()];
    for (const el of elements) {
      this.views.get(el)?.();
      this.views.delete(el);
    }
    return elements;
  }

  /** Remplace la capture (autre caméra) sans changer de piste pour l'interface. */
  replace(next: MediaStreamTrack): void {
    const elements = [...this.views.keys()];
    this.detach();
    this.mediaStreamTrack = next;
    for (const el of elements) this.attach(el);
  }
}

abstract class Publication {
  isMuted = false;
  track: NativeTrack | undefined;

  constructor(readonly trackSid: string, readonly trackName: string, readonly source: Track.Source, readonly kind: Track.Kind) {}

  get videoTrack(): NativeTrack | undefined {
    return this.kind === Track.Kind.Video ? this.track : undefined;
  }

  get audioTrack(): NativeTrack | undefined {
    return this.kind === Track.Kind.Audio ? this.track : undefined;
  }
}

class RemotePublication extends Publication {
  /** Ce que l'interface a demandé ; `isSubscribed` est ce que le moteur reçoit. */
  wanted = false;

  constructor(private engine: EngineLink, track: EngineTrack) {
    super(track.sid, track.name, track.source as Track.Source, track.audio ? Track.Kind.Audio : Track.Kind.Video);
    this.isMuted = track.muted;
  }

  get isSubscribed(): boolean {
    return this.track !== undefined;
  }

  setSubscribed(on: boolean): void {
    this.wanted = on;
    this.engine.request('subscribe', { sid: this.trackSid, on })
      .catch((err: unknown) => console.warn('[VOICE] Subscription failed:', err));
  }
}

abstract class Participant<P extends Publication> {
  readonly trackPublications = new Map<string, P>();
  sid = '';
  name = '';
  connectionQuality: ConnectionQuality = ConnectionQuality.Unknown;

  constructor(public identity: string) {}

  getTrackPublications(): P[] {
    return [...this.trackPublications.values()];
  }

  getTrackPublication(source: Track.Source): P | undefined {
    return this.getTrackPublications().find((p) => p.source === source);
  }

  get isMicrophoneEnabled(): boolean {
    return this.enabled(Track.Source.Microphone);
  }

  get isCameraEnabled(): boolean {
    return this.enabled(Track.Source.Camera);
  }

  get isScreenShareEnabled(): boolean {
    return this.enabled(Track.Source.ScreenShare);
  }

  private enabled(source: Track.Source): boolean {
    const publication = this.getTrackPublication(source);
    return !!publication && !publication.isMuted;
  }
}

class RemoteParticipant extends Participant<RemotePublication> {
  /** Le volume passe par `useAudioTrackPlayer`, comme pour les autres salons. */
  setVolume(): void {}
}

class LocalPublication extends Publication {
  constructor(private room: NativeRoom, track: NativeTrack, name: string) {
    super(track.sid, name, track.source, track.kind);
    this.track = track;
  }

  get isSubscribed(): boolean {
    return true;
  }

  mute(): Promise<void> {
    return this.setMuted(true);
  }

  unmute(): Promise<void> {
    return this.setMuted(false);
  }

  private async setMuted(on: boolean): Promise<void> {
    const media = this.track?.mediaStreamTrack;
    if (this.isMuted === on || !isNativeTrack(media)) return;
    await this.room.engineLink.request('mute', { capture: media.capture, on });
    this.isMuted = on;
    this.room.emit(on ? RoomEvent.TrackMuted : RoomEvent.TrackUnmuted, this, this.room.localParticipant);
  }
}

class LocalParticipant extends Participant<LocalPublication> {
  constructor(private room: NativeRoom) {
    super('');
  }

  async publishData(payload: Uint8Array, options: { reliable?: boolean } = {}): Promise<void> {
    let text = '';
    payload.forEach((byte) => { text += String.fromCharCode(byte); });
    await this.room.engineLink.request('data', { payload: btoa(text), reliable: options.reliable ?? false });
  }

  async publishTrack(track: MediaStreamTrack, options: TrackPublishOptions = {}): Promise<LocalPublication> {
    const source = options.source ?? Track.Source.Unknown;
    if (!isNativeTrack(track) || track.capture === null) throw new Error('Not a capture of the voice engine');
    const encoding = (source === Track.Source.ScreenShare ? options.screenShareEncoding : undefined) ?? options.videoEncoding;
    const name = options.name ?? '';
    await this.room.engineLink.request('publish', {
      capture: track.capture,
      source,
      name,
      bitrate: Math.round(encoding?.maxBitrate ?? 2_000_000),
      fps: encoding?.maxFramerate ?? 30,
    });
    const publication = new LocalPublication(this.room, new NativeTrack(track, source, track.id), name);
    this.trackPublications.set(publication.trackSid, publication);
    // Un partage arrêté depuis le bureau se retire de lui-même ; la caméra est suivie par
    // l'application, qui dit pourquoi elle s'est arrêtée.
    if (source === Track.Source.ScreenShare) {
      track.addEventListener('ended', () => { void this.unpublishTrack(track); }, { once: true });
    }
    this.room.emit(RoomEvent.LocalTrackPublished, publication, this);
    return publication;
  }

  async unpublishTrack(track: NativeTrack | MediaStreamTrack, stop = true): Promise<void> {
    const publication = this.getTrackPublications()
      .find((p) => p.track === track || p.track?.mediaStreamTrack === track);
    const media = publication?.track?.mediaStreamTrack;
    if (!publication || !isNativeTrack(media)) return;
    this.trackPublications.delete(publication.trackSid);
    publication.track?.detach();
    this.room.emit(RoomEvent.LocalTrackUnpublished, publication, this);
    if (!this.room.engineLink.alive) return;
    await this.room.engineLink.request('unpublish', { capture: media.capture });
    if (stop) media.stop();
  }

  async setCameraEnabled(
    on: boolean,
    capture: VideoCaptureOptions = {},
    options: TrackPublishOptions = {},
  ): Promise<LocalPublication | undefined> {
    const current = this.getTrackPublication(Track.Source.Camera);
    if (current) {
      await (on ? current.unmute() : current.mute());
      return current;
    }
    if (!on) return undefined;
    const track = await this.room.openCamera(typeof capture.deviceId === 'string' ? capture.deviceId : null, capture);
    try {
      return await this.publishTrack(track, { ...options, source: Track.Source.Camera });
    } catch (err) {
      track.stop();
      throw err;
    }
  }

  async setMicrophoneEnabled(on: boolean): Promise<void> {
    await this.room.engineLink.request('mic', { on });
  }
}

export class NativeRoom extends Emitter {
  name = '';
  state = ConnectionState.Disconnected;
  readonly localParticipant = new LocalParticipant(this);
  readonly remoteParticipants = new Map<string, RemoteParticipant>();
  private stopListening: (() => void) | null = null;
  private stopAudioSettings: (() => void) | null = null;
  private captures = new Map<number, NativeMediaTrack>();
  private cameraOptions: VideoCaptureOptions = {};
  /** Avant la fin de `connect`, l'application n'attend aucun événement de participant. */
  private quiet = true;

  constructor(readonly engineLink: EngineLink) {
    super();
  }

  /** Le même objet, sous le type attendu par le reste de l'application. */
  asRoom(): Room {
    return this as unknown as Room;
  }

  async connect(url: string, token: string): Promise<void> {
    this.stopListening = this.engineLink.on((event) => this.receive(event));
    this.setState(ConnectionState.Connecting);
    try {
      const stopAudioSettings = await followAudioSettings(this.engineLink);
      // Quitté pendant la préparation du son : `finish` est déjà passé, rien ne l'arrêterait,
      // et `connect` partirait après `disconnect`, laissant le moteur dans le salon.
      if (!this.stopListening) {
        stopAudioSettings();
        throw new Error('Voice connection cancelled');
      }
      this.stopAudioSettings = stopAudioSettings;
      const self = await this.engineLink.request<{ identity: string; sid: string; name: string }>('connect', { url, token });
      if (!this.stopListening) throw new Error('Voice connection cancelled');
      this.localParticipant.identity = self.identity;
      this.localParticipant.sid = self.sid;
      this.name = self.name;
    } catch (err) {
      this.finish(DisconnectReason.JOIN_FAILURE);
      throw err;
    }
    this.quiet = false;
    this.setState(ConnectionState.Connected);
    this.emit(RoomEvent.Connected);
  }

  async disconnect(): Promise<void> {
    if (!this.stopListening) return;
    this.finish(DisconnectReason.CLIENT_INITIATED);
    if (this.engineLink.alive) await this.engineLink.request('disconnect');
  }

  async openCamera(deviceId: string | null, options: VideoCaptureOptions): Promise<MediaStreamTrack & NativeMediaTrack> {
    this.cameraOptions = options;
    const label = await deviceLabel(deviceId, 'videoinput');
    const wanted = {
      width: options.resolution?.width ?? 1280,
      height: options.resolution?.height ?? 720,
      fps: Math.round(options.resolution?.frameRate ?? 30),
    };
    const opened = await this.engineLink.request<{ capture: number; width: number; height: number }>('camera', { label, ...wanted });
    return this.adopt(opened, label ?? '', { frameRate: wanted.fps, ...(deviceId ? { deviceId } : {}) });
  }

  /** Ouvre le sélecteur du bureau et rend la capture, pas encore publiée. */
  async openScreen(options: { width: number; height: number; frameRate: number }): Promise<MediaStream> {
    try {
      const opened = await this.engineLink.request<{ capture: number; width: number; height: number }>('screen', {
        width: options.width, height: options.height, fps: options.frameRate,
      });
      return createStream([this.adopt(opened, '', { frameRate: options.frameRate })]);
    } catch (err) {
      // Même erreur que getDisplayMedia : annuler n'est pas une panne.
      if (err instanceof Error && err.message === 'annulé') throw new DOMException('Capture cancelled', 'NotAllowedError');
      throw err;
    }
  }

  async switchActiveDevice(kind: MediaDeviceKind, deviceId: string): Promise<boolean> {
    const publication = this.localParticipant.getTrackPublication(Track.Source.Camera);
    const previous = publication?.track?.mediaStreamTrack;
    if (kind !== 'videoinput' || !publication?.track || !isNativeTrack(previous)) return true;
    // L'encodage suit la capture : on republie, sous la même annonce pour l'application.
    const paused = publication.isMuted;
    await this.engineLink.request('unpublish', { capture: previous.capture });
    previous.stop();
    const next = await this.openCamera(deviceId, this.cameraOptions);
    await this.engineLink.request('publish', {
      capture: next.capture, source: Track.Source.Camera, name: publication.trackName, bitrate: 2_000_000, fps: 30,
    });
    if (paused) await this.engineLink.request('mute', { capture: next.capture, on: true });
    publication.track.replace(next);
    publication.track.emit('restarted', publication.track);
    return true;
  }

  /** Nouveau débit d'une vidéo publiée, sans la republier. */
  async setEncoding(source: Track.Source, bitrate: number, fps: number): Promise<boolean> {
    const media = this.localParticipant.getTrackPublication(source)?.track?.mediaStreamTrack;
    if (!isNativeTrack(media)) return false;
    await this.engineLink.request('encoding', { capture: media.capture, bitrate: Math.round(bitrate), fps });
    return true;
  }

  /** La piste d'une mesure du moteur : une capture d'ici, ou une piste distante reçue. */
  findTrack({ capture, sid }: { capture?: number; sid?: string }): MediaStreamTrack | null {
    const participant = capture === undefined ? [...this.remoteParticipants.values()] : [this.localParticipant];
    for (const publication of participant.flatMap((p): Publication[] => p.getTrackPublications())) {
      const media = publication.track?.mediaStreamTrack;
      if (isNativeTrack(media) && (capture === undefined ? publication.trackSid === sid : media.capture === capture)) return media;
    }
    return null;
  }

  private adopt(
    opened: { capture: number; width: number; height: number },
    label: string,
    settings: MediaTrackSettings,
  ): MediaStreamTrack & NativeMediaTrack {
    const track = new NativeMediaTrack(this.engineLink, 'video', { capture: opened.capture }, label, {
      width: opened.width, height: opened.height, ...settings,
    });
    this.captures.set(opened.capture, track);
    return track as unknown as MediaStreamTrack & NativeMediaTrack;
  }

  private setState(state: ConnectionState): void {
    if (this.state === state) return;
    this.state = state;
    this.emit(RoomEvent.ConnectionStateChanged, state);
  }

  private notify(event: RoomEvent, ...args: unknown[]): void {
    if (!this.quiet) this.emit(event, ...args);
  }

  private finish(reason?: DisconnectReason): void {
    if (!this.stopListening) return;
    this.stopListening();
    this.stopListening = null;
    this.stopAudioSettings?.();
    this.stopAudioSettings = null;
    setRemoteLevels({});
    for (const participant of [...this.remoteParticipants.values()]) this.remove(participant);
    for (const publication of this.localParticipant.getTrackPublications()) {
      this.localParticipant.trackPublications.delete(publication.trackSid);
      publication.track?.detach();
      this.notify(RoomEvent.LocalTrackUnpublished, publication, this.localParticipant);
    }
    // Le moteur a déjà fermé ses captures : il ne reste qu'à le dire à l'interface.
    for (const track of this.captures.values()) track.readyState = 'ended';
    this.captures.clear();
    this.setState(ConnectionState.Disconnected);
    this.emit(RoomEvent.Disconnected, reason);
  }

  private receive(event: EngineEvent): void {
    switch (event.ev) {
      case 'room':
        this.apply(event.participants);
        break;
      case 'levels':
        setRemoteLevels(event.remote);
        AudioManager.getInstance().reportNativeLevel({ levelDb: event.mic, active: event.active });
        break;
      case 'data': {
        const payload = Uint8Array.from(atob(event.payload), (c) => c.charCodeAt(0));
        this.notify(RoomEvent.DataReceived, payload, event.identity ? this.remoteParticipants.get(event.identity) : undefined);
        break;
      }
      case 'quality': {
        const participant = event.identity === this.localParticipant.identity
          ? this.localParticipant
          : this.remoteParticipants.get(event.identity);
        const known = Object.values(ConnectionQuality) as string[];
        const quality = known.includes(event.quality) ? event.quality as ConnectionQuality : ConnectionQuality.Unknown;
        // Le SDK Rust transmet chaque relevé ; livekit-client ne signale que les changements
        // (chaque signal recrée la carte des qualités du store et refait le rendu des abonnés).
        if (!participant || participant.connectionQuality === quality) break;
        participant.connectionQuality = quality;
        this.notify(RoomEvent.ConnectionQualityChanged, quality, participant);
        break;
      }
      case 'state':
        if (event.state === 'reconnecting') this.setState(ConnectionState.Reconnecting);
        else if (!this.quiet) this.resume();
        break;
      case 'ended':
        this.captures.get(event.capture)?.end();
        this.captures.delete(event.capture);
        break;
      case 'audio_error':
        this.emit('nativeAudioError', event.message);
        break;
      case 'disconnected':
        this.finish(event.reason as DisconnectReason);
        break;
      case 'closed':
        this.finish();
        break;
      case 'gone':
        break;
    }
  }

  /** Reconnexion terminée : le moteur a republié nos pistes, on redemande celles des autres. */
  private resume(): void {
    // Pour les spectateurs, notre partage vient de finir puis de revenir : le signaler
    // comme le SDK web laisse l'application leur dire de le reprendre.
    const share = this.localParticipant.getTrackPublication(Track.Source.ScreenShare);
    if (share && this.state === ConnectionState.Reconnecting) {
      this.emit(RoomEvent.LocalTrackUnpublished, share, this.localParticipant);
      this.emit(RoomEvent.LocalTrackPublished, share, this.localParticipant);
    }
    for (const participant of this.remoteParticipants.values()) {
      for (const publication of participant.trackPublications.values()) {
        if (publication.wanted && !publication.isSubscribed) publication.setSubscribed(true);
      }
    }
    this.setState(ConnectionState.Connected);
  }

  private apply(participants: EngineParticipant[]): void {
    const present = new Map(participants.map((p) => [p.identity, p]));
    for (const participant of [...this.remoteParticipants.values()]) {
      const next = present.get(participant.identity);
      // Un autre sid : la personne est partie puis revenue entre deux relevés.
      if (!next || next.sid !== participant.sid) this.remove(participant);
    }
    for (const next of participants) {
      let participant = this.remoteParticipants.get(next.identity);
      if (!participant) {
        participant = new RemoteParticipant(next.identity);
        participant.sid = next.sid;
        this.remoteParticipants.set(next.identity, participant);
        participant.name = next.name;
        this.notify(RoomEvent.ParticipantConnected, participant);
      }
      const tracks = new Map(next.tracks.map((t) => [t.sid, t]));
      for (const publication of participant.getTrackPublications()) {
        if (!tracks.has(publication.trackSid)) this.unpublished(participant, publication);
      }
      for (const track of next.tracks) this.applyTrack(participant, track);
    }
  }

  private applyTrack(participant: RemoteParticipant, next: EngineTrack): void {
    let publication = participant.trackPublications.get(next.sid);
    if (!publication) {
      publication = new RemotePublication(this.engineLink, next);
      participant.trackPublications.set(next.sid, publication);
      this.notify(RoomEvent.TrackPublished, publication, participant);
    }
    if (next.subscribed && !publication.track) {
      const media = new NativeMediaTrack(this.engineLink, next.audio ? 'audio' : 'video', { sid: next.sid }, '', next.audio
        ? {} : { width: next.width, height: next.height });
      publication.track = new NativeTrack(media as unknown as MediaStreamTrack, publication.source, next.sid);
      this.notify(RoomEvent.TrackSubscribed, publication.track, publication, participant);
    } else if (!next.subscribed && publication.track) {
      this.unsubscribed(participant, publication);
    }
    const media = publication.track?.mediaStreamTrack;
    if (isNativeTrack(media) && next.width) media.settings = { width: next.width, height: next.height };
    if (publication.isMuted !== next.muted) {
      publication.isMuted = next.muted;
      this.notify(next.muted ? RoomEvent.TrackMuted : RoomEvent.TrackUnmuted, publication, participant);
    }
  }

  private unsubscribed(participant: RemoteParticipant, publication: RemotePublication): void {
    const track = publication.track;
    if (!track) return;
    track.detach();
    publication.track = undefined;
    if (isNativeTrack(track.mediaStreamTrack)) {
      track.mediaStreamTrack.readyState = 'ended';
      track.mediaStreamTrack.dispatchEvent(new Event('ended'));
    }
    this.notify(RoomEvent.TrackUnsubscribed, track, publication, participant);
  }

  private unpublished(participant: RemoteParticipant, publication: RemotePublication): void {
    this.unsubscribed(participant, publication);
    participant.trackPublications.delete(publication.trackSid);
    this.notify(RoomEvent.TrackUnpublished, publication, participant);
  }

  private remove(participant: RemoteParticipant): void {
    for (const publication of participant.getTrackPublications()) this.unpublished(participant, publication);
    this.remoteParticipants.delete(participant.identity);
    this.notify(RoomEvent.ParticipantDisconnected, participant);
  }
}

export function asNativeRoom(room: unknown): NativeRoom | null {
  return room instanceof NativeRoom ? room : null;
}
