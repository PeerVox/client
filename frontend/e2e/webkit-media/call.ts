// Appel de bout en bout : who=app (WebKitGTK : micro, caméra, partage d'écran fictifs
// tout en recevant, puis coupe et remet chaque vidéo) et who=peer (autre navigateur : publie un son, mesure ce qu'il reçoit).
import { BackupCodecPolicy, Room, RoomEvent, Track, type RemoteTrackPublication, type TrackPublishOptions } from 'livekit-client';
import { installRtcDiagnostics } from '../../src/utils/rtcDiagnostics';
import { disableSignalResume, installWebKitGtkWorkarounds, renegotiateAfterPublish } from '../../src/utils/webkitGtk';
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
  c.style.cssText = 'width:160px;height:90px'; // en taille réelle, elle pousserait les vidéos hors de la page, donc en pause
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
      if (s.type === 'inbound-rtp') out.push(`reçu ${s.kind} ${s.bytesReceived}o ${s.framesDecoded ?? ''} ${s.frameWidth ?? ''}${s.kind === 'audio' ? ` énergie=${(s.totalAudioEnergy ?? 0).toFixed(4)}` : ''}`);
    });
  }
  log(`${who} ${label}: ${out.join(' | ') || 'aucune statistique RTP'}`);
  if (who !== 'peer') return;
  // Couleur du centre de chaque vidéo reçue : une image noire se voit ici, pas dans les octets.
  const probe = Object.assign(document.createElement('canvas'), { width: 9, height: 9 }).getContext('2d')!;
  const seen = [...document.querySelectorAll('video')].filter((v) => v.videoWidth > 2).map((v) => {
    probe.drawImage(v, 0, 0, 9, 9);
    return `${v.videoWidth}x${v.videoHeight} rgb(${[...probe.getImageData(4, 4, 1, 1).data].slice(0, 3)}) t=${v.currentTime.toFixed(1)}`;
  });
  if (seen.length) log(`peer image ${label} ${seen.join(' ; ')}`);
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
  // Canaux de données : le journal dit lesquels se ferment, dcferme=1 les ferme tous avant la caméra.
  const channels: RTCDataChannel[] = [];
  const createChannel = Native.prototype.createDataChannel;
  Native.prototype.createDataChannel = function (label, init) {
    const channel = createChannel.call(this, label, init);
    channels.push(channel);
    for (const type of ['open', 'close', 'error']) {
      channel.addEventListener(type, () => log(`${who} canal ${label} ${type} id=${channel.id}`));
    }
    return channel;
  };
  const addIce = Wrapped.prototype.addIceCandidate;
  Wrapped.prototype.addIceCandidate = function (c?: any) {
    log(`${who} candidat distant ${c?.candidate?.split(' ').slice(2).join(' ')}`);
    return addIce.call(this, c);
  } as typeof addIce;
  const apply = Wrapped.prototype.setConfiguration;
  Wrapped.prototype.setConfiguration = function (c) { const f = only(c)!; log(`${who} setConfiguration ${JSON.stringify((f.iceServers ?? []).map((s) => s.urls))}`); return apply.call(this, f); };
  const config = await (await fetch('./config.json')).json();
  const room = new Room({
    // web=1 : les options du client dans un navigateur ; sinon, celles de l'application sous Linux.
    adaptiveStream: (q.get('adaptatif') ?? q.get('web')) === '1',
    singlePeerConnection: (q.get('unique') ?? q.get('web')) === '1',
    dynacast: true,
    publishDefaults: { videoCodec: 'h264', simulcast: false },
  });
  if (q.get('reprise') !== '1') disableSignalResume(room);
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
  // Ce que le serveur demande : un « leave » précède la coupure du signal qu'il impose.
  const client = (room.engine as any).client;
  const onLeave = client.onLeave;
  client.onLeave = (leave: any) => { log(`${who} LEAVE reçu`, { action: leave?.action, reason: leave?.reason }); onLeave?.(leave); };
  await publish(await tone(), Track.Source.Microphone);
  // video=vp9|h264|vp8 : l'autre participant partage aussi un écran, comme les clients Chromium.
  // Firefox ne publie pas en VP9 (repli sur VP8) : pour ce codec, prendre un Chromium.
  if (who === 'peer' && q.get('video')) {
    const videoCodec = q.get('video') as 'vp9' | 'h264' | 'vp8';
    await room.localParticipant.publishTrack(canvas(1920, 1080), { source: Track.Source.ScreenShare, videoCodec, name: 'screen', ...(q.get('video') === 'h264' ? { backupCodec: false } : {}) });
    log(`peer publié ${videoCodec}`);
  }
  if (who === 'app' && q.get('suite') === 'camera') {
    // Caméra du portail allumée, coupée, remise ; un trou dans le battement = fil principal bloqué.
    const t0 = performance.now();
    const at = () => `[${((performance.now() - t0) / 1000).toFixed(1)}s]`;
    let last = performance.now();
    setInterval(() => { const d = performance.now() - last; last += d; if (d > 400) log(`app ${at()} BLOQUÉ ${Math.round(d)} ms`); }, 100);
    room.on(RoomEvent.Reconnected, () => log(`app ${at()} reconnecté`));
    const cameras = async () => (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput');
    const camera = async (on: boolean) => {
      const pub = room.localParticipant.getTrackPublication(Track.Source.Camera);
      log(`app ${at()} caméra ${on ? 'ON' : 'OFF'}`);
      try {
        if (!on) { if (pub?.track) await room.localParticipant.unpublishTrack(pub.track, true); return; }
        const list = await cameras();
        const fake = list.find((d) => d.label.includes('Banc'));
        if (!fake) log('app caméras', list.map((d) => [d.label, d.deviceId.slice(0, 6)]));
        log(`app ${at()} caméra trouvée ${fake?.label ?? 'AUCUNE'}`);
        if (!fake) return; // jamais la vraie caméra
        await room.localParticipant.setCameraEnabled(true, { deviceId: { exact: fake.deviceId }, resolution: { width: 1280, height: 720 }, frameRate: 30 }, { ...options(Track.Source.Camera), name: 'camera' });
        log(`app ${at()} caméra publiée`);
      } catch (e) { log(`app ${at()} caméra ÉCHEC`, String(e)); }
    };
    await sleep(3000);
    await report(room, `${at()} micro`);
    for (const on of [true, false, true, false, true]) {
      await camera(on);
      await sleep(Number(q.get('duree') ?? 6000));
      await report(room, `${at()} caméra ${on ? 'on' : 'off'}`);
    }
    log('FIN');
    return;
  }
  if (who === 'app') {
    await sleep(3000);
    await report(room, '1 micro');
    log(`app canaux ${channels.map((c) => `${c.label}=${c.readyState}`).join(' ')}`);
    if (q.get('dcferme') === '1') {
      channels.forEach((c) => c.close());
      await sleep(1000);
      log(`app canaux ${channels.map((c) => `${c.label}=${c.readyState}`).join(' ')}`);
    }
    await publish(canvas(1280, 720), Track.Source.Camera);
    await sleep(3000);
    await report(room, '2 +caméra');
    // screen=vide : une piste de partage qui ne produit aucune image (capture muette).
    // ecran=portail : vraie capture (getDisplayMedia), avec l'aperçu et les contraintes de l'application.
    const capture = async () => {
      const video = { frameRate: { ideal: 60 }, width: { ideal: 1920 }, height: { ideal: 1080 } };
      const stream = await new Promise<MediaStream>((resolve, reject) => {
        (window as any).geste = () => { navigator.mediaDevices.getDisplayMedia({ video, audio: false }).then(resolve, reject); };
        log('GESTE'); // run.py rappelle geste() comme un clic
      });
      const preview = document.createElement('video');
      // Muette et hors de la zone visible, WebKit la suspendrait.
      preview.muted = q.get('toile') !== '1';
      preview.srcObject = stream;
      if (q.get('toile') !== '1') {
        preview.style.cssText = 'position:fixed;top:0;left:0;width:240px';
        document.body.appendChild(preview);
      }
      void preview.play();
      await sleep(Number(q.get('apercu') ?? 2000));
      const track = stream.getVideoTracks()[0]!;
      log('app capture', { ...track.getSettings(), muet: track.muted, apercu: `${preview.videoWidth}x${preview.videoHeight}`, pret: preview.readyState, pause: preview.paused });
      if (q.get('toile') !== '1') return track;
      const c = document.createElement('canvas');
      c.width = 1920;
      c.height = 1080;
      const g = c.getContext('2d')!;
      let ms = 0, n = 0;
      setInterval(() => {
        const t = performance.now();
        if (preview.readyState >= 2) g.drawImage(preview, 0, 0, c.width, c.height);
        ms += performance.now() - t; n++;
      }, 33);
      setInterval(() => {
        const p = g.getImageData(960, 540, 1, 1).data;
        log(`app toile ${n} tours, ${(ms / n).toFixed(1)} ms, aperçu ${preview.videoWidth} pret=${preview.readyState} t=${preview.currentTime.toFixed(1)} pixel=${p.join(',')}`);
      }, 2000);
      return c.captureStream(30).getVideoTracks()[0]!;
    };
    const screen = q.get('ecran') === 'portail' ? await capture() : q.get('screen') === 'vide'
      ? document.createElement('canvas').captureStream(0).getVideoTracks()[0]!
      : canvas(1920, 1080);
    await publish(screen, Track.Source.ScreenShare);
    if (q.get('contraintes') === '1') {
      await screen.applyConstraints({ width: { ideal: 1920 }, height: { ideal: 1080 }, frameRate: { ideal: 60, min: 15 } })
        .then(() => log('app contraintes appliquées'), (e) => log('app contraintes refusées', String(e)));
    }
    await sleep(3000);
    await report(room, '3 +partage');
    // tenue=1 : rester 24 s caméra + partage ouverts, sans rien couper.
    for (let i = 1; q.get('tenue') === '1' && i <= 8; i++) { await sleep(3000); await report(room, `3 tenue ${i * 3}s`); }
    // coupure=1 : le signal tombe, le SDK reprend par un redémarrage ICE.
    if (q.get('coupure') === '1') {
      if (q.get('canaux') === 'fermes') { channels.forEach((c) => c.close()); await sleep(500); }
      await room.simulateScenario('signal-reconnect');
      await sleep(4000);
      await report(room, '3 signal repris');
    }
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
    for (let i = 1; i <= Number(q.get('tours') ?? 11); i++) {
      await sleep(3000);
      await report(room, `t+${i * 3}s`);
    }
  }
  log('FIN');
}
run().catch((e) => { log('ÉCHEC', `${e?.name}: ${e?.message}`); log('FIN'); });
