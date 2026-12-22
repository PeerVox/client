/**
 * Contournements du WebRTC de WebKitGTK (GStreamer `webrtcbin` 1.28), constatés
 * face à un serveur LiveKit 1.14 (banc : `e2e/webkit-media`). Sans effet ailleurs.
 *
 * 1. La première offre d'une nouvelle piste n'annonce pas `a=ssrc` : le serveur
 *    jette le RTP (« unhandled RTP ssrc »). Une seconde offre l'annonce.
 * 2. L'encodeur envoie toujours le premier type de charge de l'offre, quel que
 *    soit celui retenu par le serveur : on n'offre qu'un seul codec vidéo.
 * 3. Le simulcast n'est pas démultiplexé par le serveur : il doit rester coupé
 *    (voir `publishDefaults` dans `useLiveKit`).
 */
import type { Room } from 'livekit-client';
import { isLinuxDesktop } from './rtcDiagnostics';

export function isWebKitGtk(): boolean {
  if (!isLinuxDesktop()) return false;
  const ua = navigator.userAgent;
  return /AppleWebKit/i.test(ua) && !/Chrome|Chromium/i.test(ua);
}

let installed = false;

export function installWebKitGtkWorkarounds(): void {
  if (installed || !isWebKitGtk() || typeof RTCPeerConnection === 'undefined') return;
  installed = true;
  const addTransceiver = RTCPeerConnection.prototype.addTransceiver;
  RTCPeerConnection.prototype.addTransceiver = function (trackOrKind, init) {
    const transceiver = addTransceiver.call(this, trackOrKind, init);
    const kind = typeof trackOrKind === 'string' ? trackOrKind : trackOrKind.kind;
    if (kind === 'video' && init?.direction !== 'recvonly') {
      const h264 = RTCRtpSender.getCapabilities('video')?.codecs.filter(
        (c) =>
          c.mimeType.toLowerCase() === 'video/h264' &&
          /packetization-mode=1/.test(c.sdpFmtpLine ?? '') &&
          /profile-level-id=42e01f/.test(c.sdpFmtpLine ?? ''),
      );
      if (h264?.length) transceiver.setCodecPreferences(h264);
    }
    return transceiver;
  };
}

/** Seconde offre après une publication, pour que le serveur apprenne le SSRC. */
export async function renegotiateAfterPublish(room: Room): Promise<void> {
  if (!isWebKitGtk()) return;
  const engine = (room as unknown as { engine?: { negotiate?: () => Promise<void> } }).engine;
  try {
    await engine?.negotiate?.();
  } catch (err) {
    console.warn('[LiveKit] Renegotiation after publish failed:', err);
  }
}
