import type { EngineLink, FrameSource } from './engine';
import { showFrames } from './view';

/**
 * Doublures de `MediaStreamTrack` et `MediaStream` pour les pistes du moteur : le son et
 * les images restent chez lui, ces objets ne portent que l'état que lit l'interface.
 * Un `new MediaStream([piste])` ou un `srcObject` les refuse : passer par `isNativeTrack`,
 * `attachNative` et `createStream`.
 */
export class NativeMediaTrack extends EventTarget {
  readyState: MediaStreamTrackState = 'live';
  enabled = true;
  muted = false;
  contentHint = '';
  onended: (() => void) | null = null;
  /** Volume, pour un son distant : le moteur mixe. */
  gain: number | null = null;

  constructor(
    readonly link: EngineLink,
    readonly kind: 'audio' | 'video',
    readonly source: FrameSource,
    readonly label = '',
    public settings: MediaTrackSettings = {},
  ) {
    super();
  }

  get id(): string {
    return 'sid' in this.source ? this.source.sid : `capture-${this.source.capture}`;
  }

  get capture(): number | null {
    return 'capture' in this.source ? this.source.capture : null;
  }

  getSettings(): MediaTrackSettings {
    return { ...this.settings };
  }

  getConstraints(): MediaTrackConstraints {
    return {};
  }

  getCapabilities(): MediaTrackCapabilities {
    return {};
  }

  /** Taille et cadence d'une capture d'écran, appliquées à la volée. */
  async applyConstraints(constraints: MediaTrackConstraints = {}): Promise<void> {
    if (this.capture === null || this.readyState === 'ended') return;
    const ideal = (value: ConstrainULong | ConstrainDouble | undefined): number | undefined =>
      typeof value === 'number' ? value : value?.ideal;
    const fps = ideal(constraints.frameRate) ?? this.settings.frameRate ?? 30;
    this.settings.frameRate = fps;
    await this.link.request('limit', {
      capture: this.capture,
      width: Math.round(ideal(constraints.width) ?? 0),
      height: Math.round(ideal(constraints.height) ?? 0),
      fps: Math.round(fps),
    });
  }

  setGain(gain: number): void {
    if (this.gain === gain || !('sid' in this.source)) return;
    this.gain = gain;
    this.link.send('volume', { sid: this.source.sid, gain });
  }

  stop(): void {
    if (this.readyState === 'ended') return;
    this.readyState = 'ended';
    if (this.capture !== null) this.link.request('stop', { capture: this.capture }).catch(() => {});
  }

  /** La source s'est arrêtée d'elle-même (arrêt depuis le bureau, caméra débranchée). */
  end(): void {
    if (this.readyState === 'ended') return;
    this.stop();
    this.dispatchEvent(new Event('ended'));
    this.onended?.();
  }
}

export function isNativeTrack(track: unknown): track is MediaStreamTrack & NativeMediaTrack {
  return track instanceof NativeMediaTrack;
}

class NativeMediaStream extends EventTarget {
  readonly id = `native-${Math.random().toString(36).slice(2)}`;

  constructor(private tracks: MediaStreamTrack[]) {
    super();
  }

  get active(): boolean {
    return this.tracks.some((t) => t.readyState === 'live');
  }

  getTracks(): MediaStreamTrack[] {
    return [...this.tracks];
  }

  getVideoTracks(): MediaStreamTrack[] {
    return this.tracks.filter((t) => t.kind === 'video');
  }

  getAudioTracks(): MediaStreamTrack[] {
    return this.tracks.filter((t) => t.kind === 'audio');
  }

  addTrack(track: MediaStreamTrack): void {
    if (!this.tracks.includes(track)) this.tracks.push(track);
  }

  removeTrack(track: MediaStreamTrack): void {
    this.tracks = this.tracks.filter((t) => t !== track);
  }
}

/** `new MediaStream(tracks)`, y compris quand une piste vient du moteur. */
export function createStream(tracks: MediaStreamTrack[]): MediaStream {
  return tracks.some(isNativeTrack)
    ? (new NativeMediaStream(tracks) as unknown as MediaStream)
    : new MediaStream(tracks);
}

/**
 * Affiche une piste du moteur à la place d'un élément `<video>` : un canvas voisin en
 * reprend les classes et le style, l'élément reste en place, caché, pour React.
 */
export function attachNative(track: NativeMediaTrack, video: HTMLElement): () => void {
  const canvas = document.createElement('canvas');
  const display = video.style.display;
  const mirror = () => {
    canvas.className = video.className;
    canvas.style.cssText = video.style.cssText;
    canvas.style.display = display;
  };
  mirror();
  canvas.dataset.nativeVideo = track.id;
  video.style.display = 'none';
  video.after(canvas);
  const observer = new MutationObserver(mirror);
  observer.observe(video, { attributes: true, attributeFilter: ['class', 'style'] });
  const hide = showFrames(track.link, track.source, canvas);
  return () => {
    hide();
    observer.disconnect();
    canvas.remove();
    video.style.display = display;
  };
}

/** `video.srcObject = stream`, y compris quand la vidéo vient du moteur. */
export function attachStream(video: HTMLVideoElement, stream: MediaStream | null): () => void {
  const track = stream?.getVideoTracks()[0];
  if (isNativeTrack(track)) return attachNative(track, video);
  video.srcObject = stream;
  if (stream) video.play().catch(() => {});
  return () => {
    video.srcObject = null;
  };
}
