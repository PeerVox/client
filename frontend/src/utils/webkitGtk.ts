/**
 * Contournements du WebRTC de WebKitGTK (GStreamer `webrtcbin` 1.28), constatés
 * face à un serveur LiveKit 1.14 (banc : `e2e/webkit-media`). Sans effet ailleurs.
 *
 * 1. La première offre d'une nouvelle piste n'annonce pas `a=ssrc` : le serveur
 *    jette le RTP (« unhandled RTP ssrc »). Une seconde offre l'annonce.
 * 2. L'encodeur envoie toujours le premier type de charge de l'offre, quel que
 *    soit celui retenu par le serveur : on n'offre qu'un seul codec vidéo.
 * 3. Le simulcast n'est pas démultiplexé par le serveur : seule la couche basse
 *    part (caméra en 320 px, souvent jamais reçue). Il doit rester coupé, y
 *    compris pour la caméra (`voiceActions`) et pas seulement par défaut.
 * 4. Le partage d'écran doit demander H.264 sans codec de secours : l'offre ne
 *    contient que H.264 (point 2). Annoncer VP9 et VP8 coupe tout l'envoi, micro
 *    compris (voir `buildScreenShareOptions`).
 * 5. Une nouvelle offre pendant l'établissement de la connexion bloque DTLS : ICE
 *    aboutit, rien ne part, puis le serveur coupe. Une reconnexion complète
 *    republie toutes les pistes à ce moment-là : l'offre suivante attend.
 *
 * Couper une vidéo ferme aussi l'envoi des autres pistes ; ce défaut-là est
 * corrigé dans le module GStreamer (`src-tauri/gst`).
 */
import type { Room } from 'livekit-client';
import { isLinuxDesktop } from './rtcDiagnostics';

export function isWebKitGtk(): boolean {
  if (!isLinuxDesktop()) return false;
  const ua = navigator.userAgent;
  return /AppleWebKit/i.test(ua) && !/Chrome|Chromium/i.test(ua);
}

/** Au-delà, l'offre part quand même : mieux vaut une tentative qu'un blocage. */
const CONNECT_WAIT_MS = 8000;

/** Attend la fin de l'établissement en cours (point 5) ; immédiat si rien n'est négocié. */
function whenSettled(pc: RTCPeerConnection): Promise<void> {
  const pending = () => pc.remoteDescription !== null
    && (pc.connectionState === 'new' || pc.connectionState === 'connecting');
  if (!pending()) return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer);
      pc.removeEventListener('connectionstatechange', check);
      resolve();
    };
    const check = () => { if (!pending()) done(); };
    const timer = setTimeout(done, CONNECT_WAIT_MS);
    pc.addEventListener('connectionstatechange', check);
  });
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
  const createOffer = RTCPeerConnection.prototype.createOffer as
    (this: RTCPeerConnection, options?: RTCOfferOptions) => Promise<RTCSessionDescriptionInit>;
  RTCPeerConnection.prototype.createOffer = async function (this: RTCPeerConnection, options?: RTCOfferOptions) {
    if (!options?.iceRestart) await whenSettled(this);
    return createOffer.call(this, options);
  } as typeof RTCPeerConnection.prototype.createOffer;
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
