import type { NativeRoom } from './room';

/**
 * Les mesures du moteur, sous la forme des connexions WebRTC que lisent `useTrackStats` et
 * le journal : une par sens, avec ses pistes.
 */

/** Ce que la lecture des mesures emploie d'une `RTCPeerConnection`. */
export interface StatsConnection {
  getStats(): Promise<RTCStatsReport>;
  getSenders(): StatsEndpoint[];
  getReceivers(): StatsEndpoint[];
}

interface StatsEndpoint {
  track: Pick<MediaStreamTrack, 'id' | 'readyState' | 'getSettings'> | null;
  getStats(): Promise<RTCStatsReport>;
}

/** Le micro est tenu par le moteur : l'interface n'en a pas de piste. */
export const NATIVE_MIC_ID = 'native-mic';
const MIC: StatsEndpoint['track'] = { id: NATIVE_MIC_ID, readyState: 'live', getSettings: () => ({}) };

export interface EngineReport {
  id: string;
  type: string;
  track?: { capture?: number; sid?: string; mic?: boolean };
  [field: string]: unknown;
}

const reportOf = (reports: EngineReport[]) => new Map(reports.map((r) => [r.id, r])) as unknown as RTCStatsReport;

export async function nativeConnections(room: NativeRoom): Promise<StatsConnection[]> {
  const sides = await room.engineLink.request<EngineReport[][]>('stats');
  return sides.filter((side) => side.length > 0).map((side) => {
    const endpoints = (type: string): StatsEndpoint[] => side.filter((r) => r.type === type).map((r) => ({
      track: r.track?.mic ? MIC : room.findTrack(r.track ?? {}),
      // Avec son codec : ces identifiants se répètent d'une connexion à l'autre.
      getStats: async () => reportOf([r, ...side.filter((c) => c.id === r.codecId)]),
    }));
    return {
      getStats: async () => reportOf(side),
      getSenders: () => endpoints('outbound-rtp'),
      getReceivers: () => endpoints('inbound-rtp'),
    };
  });
}
