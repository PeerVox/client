/**
 * Liaison avec le moteur vocal natif (Linux et macOS, voice-engine/) : requêtes et événements en
 * JSON, images en binaire. Le moteur est un programme à part, joint par une connexion
 * locale dont l'adresse contient une clé tirée à chaque lancement.
 */

/** En-tête d'une image : case, largeur, hauteur, numéro (u32 petit-boutistes). */
export const FRAME_HEADER = 16;

export interface EngineTrack {
  sid: string;
  name: string;
  source: string;
  audio: boolean;
  muted: boolean;
  /** Le moteur reçoit réellement la piste. */
  subscribed: boolean;
  width: number;
  height: number;
}

export interface EngineParticipant {
  identity: string;
  sid: string;
  name: string;
  tracks: EngineTrack[];
}

export type EngineEvent =
  | { ev: 'room'; participants: EngineParticipant[] }
  | { ev: 'state'; state: 'reconnecting' | 'connected' }
  | { ev: 'data'; identity: string | null; payload: string }
  | { ev: 'quality'; identity: string; quality: string }
  | { ev: 'levels'; mic: number; active: boolean; remote: Record<string, number> }
  | { ev: 'ended'; capture: number }
  | { ev: 'gone'; slot: number }
  | { ev: 'audio_error'; message: string }
  | { ev: 'disconnected'; reason: number }
  /** La liaison est tombée : le moteur s'est arrêté. */
  | { ev: 'closed' };

export type FrameSource = { sid: string } | { capture: number };

interface Pending {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
}

export class EngineLink {
  private nextId = 1;
  private nextSlot = 1;
  private pending = new Map<number, Pending>();
  private listeners = new Set<(event: EngineEvent) => void>();
  private frames = new Map<number, (frame: ArrayBuffer | null) => void>();

  private constructor(private socket: WebSocket) {
    socket.binaryType = 'arraybuffer';
    socket.onmessage = ({ data }) => this.receive(data as string | ArrayBuffer);
    socket.onclose = () => {
      for (const { reject } of this.pending.values()) reject(new Error('voice engine stopped'));
      this.pending.clear();
      this.emit({ ev: 'closed' });
    };
  }

  static open(url: string, timeoutMs = 5000): Promise<EngineLink> {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(url);
      const timer = setTimeout(() => {
        socket.close();
        reject(new Error('voice engine did not answer'));
      }, timeoutMs);
      socket.onopen = () => {
        clearTimeout(timer);
        resolve(new EngineLink(socket));
      };
      socket.onerror = () => {
        clearTimeout(timer);
        reject(new Error('voice engine unreachable'));
      };
    });
  }

  get alive(): boolean {
    return this.socket.readyState === WebSocket.OPEN;
  }

  request<T = null>(op: string, fields: Record<string, unknown> = {}): Promise<T> {
    if (!this.alive) return Promise.reject(new Error('voice engine stopped'));
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
      this.socket.send(JSON.stringify({ id, op, ...fields }));
    });
  }

  /** Sans réponse attendue : demandes d'images, volumes. */
  send(op: string, fields: Record<string, unknown>): void {
    if (this.alive) this.socket.send(JSON.stringify({ op, ...fields }));
  }

  on(listener: (event: EngineEvent) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Réserve une case d'affichage ; `receive(null)` signale que la vidéo n'existe plus. */
  openSlot(receive: (frame: ArrayBuffer | null) => void): number {
    const slot = this.nextSlot++;
    this.frames.set(slot, receive);
    return slot;
  }

  closeSlot(slot: number): void {
    if (this.frames.delete(slot)) this.send('hide', { slot });
  }

  close(): void {
    this.socket.close();
  }

  private emit(event: EngineEvent): void {
    for (const listener of [...this.listeners]) {
      try {
        listener(event);
      } catch (err) {
        console.error('[VOICE] engine event handler failed', event.ev, err);
      }
    }
  }

  private receive(data: string | ArrayBuffer): void {
    if (typeof data !== 'string') {
      if (data.byteLength < FRAME_HEADER) return;
      this.frames.get(new DataView(data).getUint32(0, true))?.(data);
      return;
    }
    const message = JSON.parse(data) as { id?: number; ok?: unknown; error?: string } & EngineEvent;
    if (message.id !== undefined) {
      const pending = this.pending.get(message.id);
      this.pending.delete(message.id);
      if (message.error !== undefined) pending?.reject(new Error(message.error));
      else pending?.resolve(message.ok);
      return;
    }
    if (message.ev === 'gone') this.frames.get(message.slot)?.(null);
    this.emit(message);
  }
}
