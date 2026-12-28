/**
 * Relevé périodique d'un appel dans `diagnostics.log` (shell Tauri seulement) :
 * ce qui circule réellement, sans jeton, identité ni adresse IP.
 */
import { RoomEvent, type Room } from 'livekit-client';
import { AudioManager } from '../audio/AudioManager';
import { logDiagnostic } from '../platform/diagnostics';
import { isTauriShell } from '../platform/platform';
import { discoverPeerConnections } from './livekitInternals';
import { asNativeRoom, type NativeRoom } from '../nativeVoice/room';
import type { EngineReport } from '../nativeVoice/stats';

const PERIOD_MS = 5000;

/** Lignes audio d'un SDP, sans identifiants ICE ni empreintes. */
function audioLines(sdp: string | undefined): string[] {
  return (sdp ?? '')
    .split('\r\nm=')
    .filter((section) => section.startsWith('audio'))
    .map((section) => {
      const lines = section.split('\r\n');
      const value = (prefix: string) => lines.filter((l) => l.startsWith(prefix)).map((l) => l.slice(prefix.length));
      return [
        `port ${lines[0]!.split(' ')[1]}`,
        `mid ${value('a=mid:')[0]}`,
        lines.find((l) => /^a=(sendrecv|sendonly|recvonly|inactive)$/.test(l))?.slice(2),
        `codecs ${value('a=rtpmap:').map((v) => v.replace('/48000/2', '')).join(',')}`,
        `msid ${value('a=msid:')[0] ?? '-'}`,
        `ssrc ${[...new Set(value('a=ssrc:').map((v) => v.split(' ')[0]))].join('+') || '-'}`,
      ].join(' | ');
    });
}

async function peerSummary(pc: RTCPeerConnection) {
  const report = await pc.getStats();
  const rtp: Record<string, unknown>[] = [];
  let pair: string | undefined;
  report.forEach((s: any) => {
    if (s.type === 'outbound-rtp') rtp.push({ out: s.kind, bytes: s.bytesSent, frames: s.framesEncoded });
    if (s.type === 'inbound-rtp') rtp.push({ in: s.kind, bytes: s.bytesReceived, frames: s.framesDecoded });
    if (s.type === 'candidate-pair' && s.state === 'succeeded' && s.nominated) {
      const local: any = report.get(s.localCandidateId);
      const remote: any = report.get(s.remoteCandidateId);
      pair = `${local?.candidateType}/${local?.protocol} > ${remote?.candidateType}/${remote?.protocol}`;
    }
  });
  return {
    ice: pc.iceConnectionState,
    state: pc.connectionState,
    pair,
    rtp,
    offer: audioLines(pc.remoteDescription?.sdp),
    answer: audioLines(pc.localDescription?.sdp),
  };
}

function micPeak(): number {
  const analyser = AudioManager.getInstance().getAnalyserNode();
  const samples = new Float32Array(analyser.fftSize);
  analyser.getFloatTimeDomainData(samples);
  return Number(samples.reduce((max, v) => Math.max(max, Math.abs(v)), 0).toFixed(4));
}

/** Le moteur natif : débits et codecs réellement employés, sans adresse ni identité. */
async function nativeSummary(room: NativeRoom) {
  const sides = await room.engineLink.request<EngineReport[][]>('stats');
  return sides.map((side) => {
    const codecs = new Map(side.filter((r) => r.type === 'codec').map((r) => [r.id, r.mimeType]));
    return side.filter((r) => r.type.endsWith('-rtp')).map((r) => ({
      [r.type === 'outbound-rtp' ? 'out' : 'in']: r.kind,
      codec: codecs.get(r.codecId as string),
      encoder: r.encoderImplementation,
      size: r.kind === 'video' ? `${r.frameWidth}x${r.frameHeight}` : undefined,
      bytes: r.bytesSent ?? r.bytesReceived,
      frames: r.framesEncoded ?? r.framesDecoded,
      lost: r.packetsLost,
      limited: r.qualityLimitationReason,
    }));
  });
}

export function startRtcTelemetry(room: Room): void {
  if (!isTauriShell()) return;
  const native = asNativeRoom(room);
  const snapshot = async () => {
    try {
      const audio = AudioManager.getInstance();
      logDiagnostic('rtc-stats', 'relevé', {
        room: room.state,
        server: room.serverInfo?.version,
        remote: [...room.remoteParticipants.values()].map((p) =>
          [...p.trackPublications.values()].map((t) => ({
            source: t.source,
            subscribed: t.isSubscribed,
            muted: t.isMuted,
          })),
        ),
        local: [...room.localParticipant.trackPublications.values()].map((t) => ({
          source: t.source,
          muted: t.isMuted,
          track: t.track?.mediaStreamTrack?.readyState,
        })),
        audioContext: audio.ensureContext().state,
        micPeak: micPeak(),
        // Lecteurs audio réellement présents dans la page.
        players: [...document.querySelectorAll('audio')].map((el) => ({
          paused: el.paused,
          muted: el.muted,
          volume: el.volume,
          time: Math.round(el.currentTime),
          ready: el.readyState,
          tracks: (el.srcObject as MediaStream | null)?.getAudioTracks().map((t) => `${t.readyState}${t.muted ? ',muted' : ''}${t.enabled ? '' : ',disabled'}`),
          error: el.error?.code,
        })),
        peers: native
          ? await nativeSummary(native)
          : await Promise.all(discoverPeerConnections(room).map(peerSummary)),
      });
    } catch (err) {
      logDiagnostic('rtc-stats', 'relevé impossible', { error: String(err) });
    }
  };
  const timer = window.setInterval(() => void snapshot(), PERIOD_MS);
  room.once(RoomEvent.Disconnected, () => window.clearInterval(timer));
}
