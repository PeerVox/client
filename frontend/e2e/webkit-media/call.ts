// Appel de bout en bout : who=app (WebKitGTK : micro, caméra, partage d'écran fictifs
// tout en recevant, puis coupe et remet chaque vidéo) et who=peer (autre navigateur : publie un son, mesure ce qu'il reçoit).
import { BackupCodecPolicy, Room, RoomEvent, Track, type RemoteTrackPublication, type TrackPublishOptions } from 'livekit-client';
import { installRtcDiagnostics } from '../../src/utils/rtcDiagnostics';
import { installWebKitGtkWorkarounds, renegotiateAfterPublish } from '../../src/utils/webkitGtk';
import { discoverPeerConnections } from '../../src/utils/livekitInternals';

const q = new URLSearchParams(location.search);
const who = q.get('who') ?? 'app';
const log = (msg: string, detail?: unknown) => {
  const line = detail === undefined ? msg : `${msg} ${JSON.stringify(detail)}`;
  const handler = (window as any).webkit?.messageHandlers?.log;
  if (handler) handler.postMessage(line);
  else console.log(line);
};
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
window.addEventListener('unhandledrejection', (e) => log('rejection', String(e.reason)));

async function tone() {
  const ctx = new AudioContext();
  await ctx.resume();
  const dest = ctx.createMediaStreamDestination();
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  gain.gain.value = 0.02;
  osc.connect(gain).connect(dest);
  osc.start();
  return dest.stream.getAudioTracks()[0]!;
}

function canvas(width: number, height: number) {
  const c = document.createElement('canvas');
  c.width = width;
  c.height = height;
  document.body.appendChild(c);
  const g = c.getContext('2d')!;
  let n = 0;
  setInterval(() => {
    g.fillStyle = `hsl(${(n += 7) % 360} 80% 50%)`;
    g.fillRect(0, 0, width, height);
  }, 33);
  return c.captureStream(30).getVideoTracks()[0]!;
}

async function report(room: Room, label: string) {
  const out: string[] = [];
  for (const pc of discoverPeerConnections(room)) {
    const stats = await pc.getStats();
    stats.forEach((s: any) => {
      if (s.type === 'outbound-rtp') out.push(`envoi ${s.kind} ${s.bytesSent}o ${s.framesEncoded ?? ''} ${s.rid ?? ''} ${s.frameWidth ?? ''}`);
      if (s.type === 'candidate-pair' && s.state === 'succeeded' && (s.nominated || s.selected)) {
        const l: any = stats.get(s.localCandidateId);
        const r: any = stats.get(s.remoteCandidateId);
        out.push(`paire ${l?.candidateType} > ${r?.candidateType} ${r?.address ?? ''}`);
      }
      if (s.type === 'inbound-rtp') out.push(`reçu ${s.kind} ${s.bytesReceived}o ${s.framesDecoded ?? ''} ${s.frameWidth ?? ''}`);
    });
  }
  log(`${who} ${label}: ${out.join(' | ') || 'aucune statistique RTP'}`);
}

async function run() {
  installRtcDiagnostics();
  installWebKitGtkWorkarounds();
  const Native = window.RTCPeerConnection;
  // turn=tls|udp : ne garder qu'une forme de serveur TURN (all par défaut).
  const keep = q.get('turn') ?? 'all';
  const only = (config?: RTCConfiguration): RTCConfiguration | undefined =>
    keep === 'all' || !config?.iceServers ? config : keep === 'stun' ? {
      // turn=stun : chaque serveur TURN UDP devient un serveur STUN (même hôte et port).
      ...config,
      iceServers: config.iceServers.flatMap((s) => [s.urls].flat())
        .filter((u) => u.startsWith('turn:'))
        .map((u) => ({ urls: u.replace(/^turn:/, 'stun:').split('?')[0]! })),
    } : {
      ...config,
      iceServers: config.iceServers
        .map((s) => ({ ...s, urls: [s.urls].flat().filter((u) => u.startsWith(keep === 'tls' ? 'turns:' : 'turn:')) }))
        .filter((s) => s.urls.length),
    };
  let count = 0;
  window.RTCPeerConnection = class extends Native {
    constructor(config?: RTCConfiguration) {
      super(only(config));
      const id = ++count;
      const urls = (config?.iceServers ?? []).flatMap((s) => [s.urls].flat());
      log(`${who} pc${id} créé, serveurs ICE ${JSON.stringify(urls)}`);
      const state = () => log(`${who} pc${id} ice=${this.iceConnectionState} état=${this.connectionState} sig=${this.signalingState}`);
      this.addEventListener('iceconnectionstatechange', state);
      setTimeout(async () => {
        const remote = (this.remoteDescription?.sdp ?? '').split('\r\n').filter((l) => l.startsWith('a=candidate')).map((l) => l.split(' ').slice(2).join(' '));
        const pairs: string[] = [];
        const stats = await this.getStats();
        stats.forEach((x: any) => {
          if (x.type !== 'candidate-pair') return;
          const l: any = stats.get(x.localCandidateId);
          const r: any = stats.get(x.remoteCandidateId);
          pairs.push(`${l?.candidateType}/${l?.protocol}>${r?.candidateType}/${r?.address}:${r?.port} ${x.state} envoyées=${x.requestsSent} réponses=${x.responsesReceived}`);
        });
        log(`${who} pc${id} distants(sdp)=${JSON.stringify(remote)} paires=${JSON.stringify(pairs)}`);
      }, 7000);
      this.addEventListener('connectionstatechange', state);
      this.addEventListener('icecandidate', (e) => e.candidate && log(`${who} pc${id} candidat local ${e.candidate.type}/${e.candidate.protocol}`));
    }
  };
  const Wrapped = window.RTCPeerConnection;
  const addIce = Wrapped.prototype.addIceCandidate;
  Wrapped.prototype.addIceCandidate = function (c?: any) {
    log(`${who} candidat distant ${c?.candidate?.split(' ').slice(2).join(' ')}`);
    return addIce.call(this, c);
  } as typeof addIce;
  const apply = Wrapped.prototype.setConfiguration;
  Wrapped.prototype.setConfiguration = function (c) { const f = only(c)!; log(`${who} setConfiguration ${JSON.stringify((f.iceServers ?? []).map((s) => s.urls))}`); return apply.call(this, f); };
  const config = await (await fetch('./config.json')).json();
  const room = new Room({
    adaptiveStream: false,
    singlePeerConnection: false, // comme l'application sous Linux
    dynacast: true,
    publishDefaults: { videoCodec: 'h264', simulcast: false },
  });
  room.on(RoomEvent.TrackSubscribed, (track) => {
    const el = track.attach();
    el.muted = true;
    el.style.cssText = 'width:160px;height:90px';
    document.body.appendChild(el);
  });
  room.on(RoomEvent.TrackPublished, (pub) => pub.setSubscribed(true));
  room.on(RoomEvent.LocalTrackPublished, () => void renegotiateAfterPublish(room));
  // room=N : salon distinct, pour lancer plusieurs scénarios en parallèle.
  const tokens = config.rooms?.[Number(q.get('room') ?? -1)] ?? config;
  await room.connect(config.url, who === 'app' ? tokens.subscriber : tokens.publisher, { autoSubscribe: q.get('auto') === '1' });
  // Comme l'application : abonnement explicite, à l'arrivée puis à chaque publication.
  room.remoteParticipants.forEach((p) => p.trackPublications.forEach((pub) => (pub as RemoteTrackPublication).setSubscribed(true)));
  log(`${who} connecté, serveur ${room.serverInfo?.version}`);
  room.on(RoomEvent.ConnectionStateChanged, (s) => log(`${who} salon ${s}`));
  // Par défaut, les options de l'application sous WebKitGTK. Pour reproduire l'ancien
  // comportement : camsim=1 (caméra en simulcast), codec=vp9, backup=1 (VP8 de secours).
  const options = (source: Track.Source): TrackPublishOptions => {
    if (source === Track.Source.Camera) {
      return { videoCodec: 'h264', videoEncoding: { maxBitrate: 2_000_000, maxFramerate: 30 }, simulcast: q.get('camsim') === '1' };
    }
    if (source !== Track.Source.ScreenShare) return {};
    const encoding = { maxBitrate: 6_000_000, maxFramerate: 60 };
    return {
      videoCodec: (q.get('codec') ?? 'h264') as 'h264' | 'vp9',
      videoEncoding: encoding,
      screenShareEncoding: encoding,
      simulcast: false,
      ...(q.get('backup') === '1'
        ? { backupCodec: { codec: 'vp8' as const, encoding: { maxBitrate: 3_000_000, maxFramerate: 30 } }, backupCodecPolicy: BackupCodecPolicy.SIMULCAST }
        : { backupCodec: false as const }),
    };
  };
  const publish = async (track: MediaStreamTrack, source: Track.Source) => {
    await room.localParticipant.publishTrack(track, { ...options(source), source, name: source });
    log(`${who} publié ${source}`);
  };
  if (q.get('rafale') === '1') {
    // Les trois pistes d'un coup, comme lors d'une reconnexion complète.
    await Promise.all([
      tone().then((t) => publish(t, Track.Source.Microphone)),
      publish(canvas(1280, 720), Track.Source.Camera),
      publish(canvas(1920, 1080), Track.Source.ScreenShare),
    ]);
    for (const n of [1, 2]) {
      await sleep(3000);
      await report(room, `rafale ${n}`);
      if (n === 1) await room.simulateScenario('full-reconnect');
      if (n === 1) await sleep(5000);
    }
    log('FIN');
    return;
  }
  await publish(await tone(), Track.Source.Microphone);
  if (who === 'app') {
    await sleep(3000);
    await report(room, '1 micro');
    await publish(canvas(1280, 720), Track.Source.Camera);
    await sleep(3000);
    await report(room, '2 +caméra');
    // screen=vide : une piste de partage qui ne produit aucune image (capture muette).
    const screen = q.get('screen') === 'vide'
      ? document.createElement('canvas').captureStream(0).getVideoTracks()[0]!
      : canvas(1920, 1080);
    await publish(screen, Track.Source.ScreenShare);
    await sleep(3000);
    await report(room, '3 +partage');
    // Puis ce que fait un vrai appel : couper et remettre chaque vidéo, perdre la connexion.
    const stop = async (source: Track.Source) => {
      const track = room.localParticipant.getTrackPublication(source)?.track;
      if (track) await room.localParticipant.unpublishTrack(track, true);
      log(`app coupé ${source}`);
    };
    const step = async (label: string) => { await sleep(3000); await report(room, label); };
    await stop(Track.Source.Camera);
    await step('4 -caméra');
    await publish(canvas(1280, 720), Track.Source.Camera);
    await step('5 +caméra');
    await stop(Track.Source.ScreenShare);
    await step('6 -partage');
    await publish(canvas(1920, 1080), Track.Source.ScreenShare);
    await step('7 +partage');
    if (q.get('reco') === '1') {
      await room.simulateScenario('full-reconnect');
      await sleep(3000);
      await step('8 reconnecté');
    }
  } else {
    for (let i = 1; i <= 11; i++) {
      await sleep(3000);
      await report(room, `t+${i * 3}s`);
    }
  }
  log('FIN');
}
run().catch((e) => { log('ÉCHEC', `${e?.name}: ${e?.message}`); log('FIN'); });
