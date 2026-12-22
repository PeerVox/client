// Banc média WebKitGTK ↔ LiveKit local : publie micro + caméra depuis une Room,
// s'abonne depuis une seconde, puis mesure le RTP réel dans les deux sens.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { useAudioTrackPlayer } from '../../src/hooks/useAudioTrackPlayer';
import { SpeakingDetector } from '../../src/audio/SpeakingDetector';
import { Room, RoomEvent, Track, LogLevel, setLogLevel } from 'livekit-client';
import { installRtcDiagnostics } from '../../src/utils/rtcDiagnostics';
import { installWebKitGtkWorkarounds, renegotiateAfterPublish } from '../../src/utils/webkitGtk';
import { discoverPeerConnections } from '../../src/utils/livekitInternals';

const q = new URLSearchParams(location.search);
const flag = (name: string, fallback: string) => q.get(name) ?? fallback;
const log = (msg: string, detail?: unknown) =>
  (window as any).webkit?.messageHandlers?.log?.postMessage(
    detail === undefined ? msg : `${msg} ${JSON.stringify(detail)}`,
  ) ?? console.log(msg, detail);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

window.addEventListener('error', (e) => log('window.error', e.message));
window.addEventListener('unhandledrejection', (e) => log('rejection', String(e.reason)));

async function micTrack(): Promise<MediaStreamTrack> {
  const raw = await navigator.mediaDevices.getUserMedia({ audio: true });
  if (flag('mic', 'webaudio') === 'raw') return raw.getAudioTracks()[0]!;
  // Même topologie qu'AudioManager : source → gain → MediaStreamDestination.
  const ctx = new AudioContext();
  await ctx.resume();
  log('audiocontext', { state: ctx.state, rate: ctx.sampleRate });
  const dest = ctx.createMediaStreamDestination();
  const src = ctx.createMediaStreamSource(raw);
  if (flag('tone', '1') === '1') {
    // Signal connu : distingue « capture muette » de « transport cassé ».
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    g.gain.value = 0.05;
    osc.connect(g).connect(dest);
    osc.start();
  }
  src.connect(dest);
  return dest.stream.getAudioTracks()[0]!.clone();
}

function canvasTrack(): MediaStreamTrack {
  const c = document.createElement('canvas');
  c.width = 1280;
  c.height = 720;
  document.body.appendChild(c);
  const g = c.getContext('2d')!;
  let n = 0;
  setInterval(() => {
    g.fillStyle = `hsl(${(n += 7) % 360} 80% 50%)`;
    g.fillRect(0, 0, c.width, c.height);
  }, 33);
  return c.captureStream(30).getVideoTracks()[0]!;
}

// Signal réellement disponible côté lecture, par le même chemin que
// useAudioTrackPlayer (MediaStreamAudioSourceNode sur la piste distante).
async function playbackPeak(track: MediaStreamTrack) {
  const ctx = new AudioContext({ sampleRate: 48000 });
  await ctx.resume();
  const an = ctx.createAnalyser();
  ctx.createMediaStreamSource(new MediaStream([track])).connect(an);
  const buf = new Float32Array(an.fftSize);
  let peak = 0;
  for (let i = 0; i < 20; i++) {
    await sleep(100);
    an.getFloatTimeDomainData(buf);
    for (const v of buf) peak = Math.max(peak, Math.abs(v));
  }
  return { peak, ctx: ctx.state };
}

async function stats(room: Room) {
  const out: Record<string, unknown>[] = [];
  for (const pc of discoverPeerConnections(room)) {
    const report = await pc.getStats();
    out.push({ ice: pc.iceConnectionState, dtls: pc.connectionState, sig: pc.signalingState });
    report.forEach((s: any) => {
      if (s.type === 'outbound-rtp') out.push({ out: s.kind, bytes: s.bytesSent, frames: s.framesEncoded, rid: s.rid });
      if (s.type === 'inbound-rtp') out.push({ in: s.kind, bytes: s.bytesReceived, frames: s.framesDecoded, energy: s.totalAudioEnergy, w: s.frameWidth });
      if (s.type === 'candidate-pair' && s.state === 'succeeded' && s.nominated) {
        const l: any = report.get(s.localCandidateId);
        const r: any = report.get(s.remoteCandidateId);
        out.push({ pair: `${l?.candidateType}/${l?.protocol} -> ${r?.candidateType}/${r?.protocol}` });
      }
    });
  }
  return out;
}

// sdp=1 : résume chaque description appliquée (sans ufrag/pwd/candidats).
function traceSdp() {
  const proto = window.RTCPeerConnection.prototype as any;
  for (const name of ['setRemoteDescription', 'setLocalDescription']) {
    const native = proto[name];
    proto[name] = async function (d?: RTCSessionDescriptionInit) {
      const brief = d?.sdp?.split('\r\n')
        .filter((l) => /^(m=|a=mid|a=sendonly|a=recvonly|a=sendrecv|a=inactive|a=ssrc:\d+ (msid|cname)|a=msid|a=group)/.test(l))
        .map((l) => l.replace(/^(m=\w+ \d+) .*/, '$1').replace(/^(a=(msid|ssrc:\d+ \w+)).*/, '$1'))
        .join(' ');
      try {
        const out = await native.call(this, d);
        const video = d?.sdp?.split("\r\nm=video")[1];
        if (video) log(`codecs ${name} ${d?.type}: m=video${video.split("\r\n")[0]!.slice(0, 80)} | ${video.split("\r\n").filter((l) => /^a=(rtpmap|fmtp)/.test(l)).slice(0, 14).map((l) => l.slice(2, 70)).join(" ; ")}`);
        log(`${name} ${d?.type ?? ''}: ${brief ?? ''}`);
        return out;
      } catch (e) {
        log(`${name} ${d?.type ?? ''} ÉCHEC ${String(e)}: ${brief ?? ''}`);
        throw e;
      }
    };
  }
}

async function run() {
  if (flag('sdp', '0') === '1') traceSdp();
  installRtcDiagnostics();
  // fix=0 : sans les contournements de l'application, pour comparer.
  const fix = flag('fix', '1') === '1';
  if (fix) installWebKitGtkWorkarounds();
  if (flag('debug', '0') === '1') setLogLevel(LogLevel.debug);
  const config = await (await fetch(flag('cfg', './config.json'))).json();
  const { url, subscriber } = config;
  // who=1|2 : publieurs supplémentaires (salon à plusieurs).
  const publisher = flag('who', '') ? config.others[Number(flag('who', '1')) - 1] : config.publisher;
  const singlePC = flag('single', '0') === '1';
  const make = () =>
    new Room({
      adaptiveStream: flag('adaptive', '1') === '1',
      dynacast: flag('dynacast', '1') === '1',
      singlePeerConnection: singlePC,
      publishDefaults: { videoCodec: flag('codec', 'h264') as any, simulcast: flag('simulcast', '0') === '1' },
    });
  const a = make();
  const b = make();
  const voices: unknown[] = [];
  const received = new Map<string, { track: any; el: HTMLMediaElement }>();
  b.on(RoomEvent.TrackPublished, (pub) => pub.setSubscribed(true));
  b.on(RoomEvent.TrackSubscribed, (track) => {
    // play=app : comme l'application (détach, détecteur de parole, lecteur du hook).
    if (flag('play', '') === 'app' && track.kind === 'audio') {
      track.detach();
      voices.push({ identity: `v${voices.length}`, isLocal: false, audioTrack: track.mediaStreamTrack });
      SpeakingDetector.getInstance().syncTracks(voices as any);
      // solo=N : seule la N-ième voix abonnée est audible, pour les mesurer une à une.
      const muted = flag('solo', '') !== '' && Number(flag('solo', '0')) !== voices.length - 1;
      const Player = () => {
        const ref = useAudioTrackPlayer({ track: track.mediaStreamTrack, volume: 1, muted });
        return createElement('audio', { ref, autoPlay: true });
      };
      createRoot(document.body.appendChild(document.createElement('div'))).render(createElement(Player));
      log('lecture par le hook de l’application');
      return;
    }
    const el = track.attach();
    // Muet : les signaux du banc ne doivent jamais sortir dans le casque. La
    // mesure passe par un AnalyserNode, elle n'en dépend pas.
    el.muted = true;
    el.volume = 0;
    // Visible : adaptiveStream met en pause une vidéo hors écran.
    el.style.cssText = 'position:fixed;left:0;top:0;width:320px;height:180px;z-index:9';
    document.body.appendChild(el);
    el.play().catch((e) => log('play refusé', `${track.kind} ${e.name}`));
    received.set(track.kind, { track, el });
    log('abonné', track.kind);
  });
  b.on(RoomEvent.TrackSubscriptionFailed, (sid, _p, err) => log('abonnement ÉCHEC', String(err)));
  for (const [name, room] of [['A', a], ['B', b]] as const) {
    room.on(RoomEvent.ConnectionStateChanged, (s) => log(`room ${name}`, s));
  }
  // role=pub|sub : chaque côté dans un navigateur différent ; both par défaut.
  const role = flag('role', 'both');
  if (role !== 'pub') {
    await b.connect(url, subscriber, { autoSubscribe: false });
    b.remoteParticipants.forEach((p) => p.trackPublications.forEach((pub) => pub.setSubscribed(true)));
  }
  if (role !== 'sub') await a.connect(url, publisher, { autoSubscribe: false });
  log('connectés');
  a.on(RoomEvent.LocalTrackPublished, () => { if (fix) void renegotiateAfterPublish(a); });
  const what = role === 'sub' ? [] : flag('publish', 'audio,video').split(',');
  if (what.includes('audio')) {
    await a.localParticipant.publishTrack(await micTrack(), { name: 'microphone', source: Track.Source.Microphone });
    log('micro publié');
  }
  if (what.includes('video')) {
    await sleep(500);
    if (flag('cam', 'device') === 'canvas') {
      await a.localParticipant.publishTrack(canvasTrack(), { name: 'camera', source: Track.Source.Camera });
    } else await a.localParticipant.setCameraEnabled(true);
    log('caméra publiée');
  }
  await sleep(Number(flag('wait', '6000')));
  log('STATS A', await stats(a));
  log('STATS B', await stats(b));
  // Chaque piste vocale reçue porte-t-elle un signal, indépendamment du lecteur ?
  for (const [i, v] of (voices as any[]).entries()) {
    log(`piste voix ${i}`, { ...(await playbackPeak(v.audioTrack)), muted: v.audioTrack.muted, state: v.audioTrack.readyState });
  }
  log('lecteurs', [...document.querySelectorAll('audio')].map((el) => [el.paused, el.muted, Math.round(el.currentTime), el.readyState]));
  const audio = received.get('audio');
  if (audio) log('signal lu', await playbackPeak(audio.track.mediaStreamTrack));
  const video = received.get('video');
  const picture = () => {
    const el = received.get('video')?.el as HTMLVideoElement | undefined;
    if (!el) return null;
    const c = document.createElement('canvas');
    c.width = c.height = 8;
    const g = c.getContext('2d')!;
    g.drawImage(el, 0, 0, 8, 8);
    return { w: el.videoWidth, h: el.videoHeight, pixel: Array.from(g.getImageData(3, 3, 1, 1).data) };
  };
  log('REÇU', { audio: !!audio, video: !!video, image: picture() });
  if (video) {
    // Un élément créé une fois le flux établi affiche-t-il l'image ?
    const late = document.createElement('video');
    late.muted = true;
    late.autoplay = true;
    late.style.cssText = 'position:fixed;left:330px;top:0;width:100px;height:60px;z-index:9';
    late.srcObject = new MediaStream([video.track.mediaStreamTrack]);
    document.body.appendChild(late);
    late.play().catch((e) => log('play tardif', e.name));
    await sleep(2500);
    log('élément tardif', { w: late.videoWidth, t: late.currentTime, muted: video.track.mediaStreamTrack.muted, premier: picture()?.w });
    // Coupure/reprise de l'abonnement : le SFU redemande alors une image clé.
    for (const pub of b.remoteParticipants.get('pub')!.videoTrackPublications.values()) {
      (pub as any).setEnabled(false);
      await sleep(600);
      (pub as any).setEnabled(true);
    }
    await sleep(2500);
    log('après image clé', { tardif: late.videoWidth, premier: picture()?.w });
  }
  if (flag('cycle', '0') === '1') {
    // Comme l'application : caméra coupée par unpublishTrack, puis republiée.
    const camera = a.localParticipant.getTrackPublication(Track.Source.Camera);
    if (camera?.track) {
      await a.localParticipant.unpublishTrack(camera.track, true);
      await sleep(1000);
      received.delete('video');
      await a.localParticipant.publishTrack(canvasTrack(), { name: 'camera', source: Track.Source.Camera });
      await sleep(5000);
      log('après cycle caméra', picture());
      log('STATS B après cycle', await stats(b));
    }
  }
  for (const [kind, { el }] of received) {
    log(`lecture ${kind}`, { paused: el.paused, t: el.currentTime, w: (el as HTMLVideoElement).videoWidth });
  }
  // Statistiques en vol au moment de fermer, comme LiveKit dans l'application.
  void stats(a).catch(() => {});
  void stats(b).catch(() => {});
  log('déconnexion A');
  await a.disconnect();
  log('déconnexion B');
  await b.disconnect();
  log('déconnecté');
  if (flag('reconnect', '0') === '1') {
    for (let i = 1; i <= 3; i++) {
      await a.connect(url, publisher, { autoSubscribe: false });
      await a.localParticipant.publishTrack(canvasTrack(), { name: 'camera', source: Track.Source.Camera });
      await sleep(3000);
      log(`reconnexion ${i}`, await stats(a));
      void stats(a).catch(() => {});
      await a.disconnect();
      log(`redéconnexion ${i}`);
    }
  }
  log('FIN');
}
run().catch((e) => { log('ÉCHEC', `${e?.name}: ${e?.message}`); log('FIN'); });
