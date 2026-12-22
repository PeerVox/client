// Sonde WebKitGTK sans serveur : capture réelle puis boucle locale entre deux
// RTCPeerConnection, avec la forme de négociation qu'utilise livekit-client
// (canaux de données d'abord, transceivers sendonly, simulcast, republication).
const q = new URLSearchParams(location.search);
const scenario = q.get('s') ?? 'capture';
const log = (msg: string, detail?: unknown) =>
  (window as any).webkit?.messageHandlers?.log?.postMessage(
    detail === undefined ? msg : `${msg} ${JSON.stringify(detail)}`,
  );
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function level(track: MediaStreamTrack, ctx: AudioContext) {
  const an = ctx.createAnalyser();
  ctx.createMediaStreamSource(new MediaStream([track])).connect(an);
  const buf = new Float32Array(an.fftSize);
  let peak = 0;
  for (let i = 0; i < 20; i++) {
    await sleep(100);
    an.getFloatTimeDomainData(buf);
    for (const v of buf) peak = Math.max(peak, Math.abs(v));
  }
  return peak;
}

async function microphone(mode: string): Promise<MediaStreamTrack> {
  const raw = await navigator.mediaDevices.getUserMedia({ audio: true });
  if (mode === 'raw') return raw.getAudioTracks()[0]!;
  const ctx = new AudioContext();
  await ctx.resume();
  const dest = ctx.createMediaStreamDestination();
  if (mode === 'tone') {
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    g.gain.value = 0.1;
    osc.connect(g).connect(dest);
    osc.start();
  } else ctx.createMediaStreamSource(raw).connect(dest);
  log('audiocontext', { state: ctx.state, rate: ctx.sampleRate });
  return dest.stream.getAudioTracks()[0]!.clone();
}

function canvasStream(): MediaStream {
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
  return c.captureStream(30);
}

async function summary(pc: RTCPeerConnection) {
  const out: unknown[] = [];
  (await pc.getStats()).forEach((s: any) => {
    if (s.type === 'outbound-rtp') out.push({ out: s.kind, bytes: s.bytesSent, frames: s.framesEncoded, rid: s.rid });
    if (s.type === 'inbound-rtp') out.push({ in: s.kind, bytes: s.bytesReceived, frames: s.framesDecoded, energy: s.totalAudioEnergy, w: s.frameWidth });
  });
  return out;
}

async function capture() {
  const before = await navigator.mediaDevices.enumerateDevices();
  log('devices avant', before.map((d) => [d.kind, d.label.slice(0, 40), d.deviceId.length]));
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true, video: true });
  const after = await navigator.mediaDevices.enumerateDevices();
  log('devices après', after.map((d) => [d.kind, d.label.slice(0, 40), d.deviceId.length]));
  for (const t of stream.getTracks()) log('track', { kind: t.kind, state: t.readyState, muted: t.muted, settings: { ...t.getSettings(), deviceId: undefined, groupId: undefined } });
  const ctx = new AudioContext();
  await ctx.resume();
  log('niveau micro brut (crête)', await level(stream.getAudioTracks()[0]!, ctx));
  log('niveau tonalité via MediaStreamDestination', await level(await microphone('tone'), ctx));
  log('setSinkId', typeof (HTMLMediaElement.prototype as any).setSinkId);
  log('codecs audio', RTCRtpSender.getCapabilities?.('audio')?.codecs.map((c) => c.mimeType));
  log('codecs vidéo', RTCRtpSender.getCapabilities?.('video')?.codecs.map((c) => `${c.mimeType} ${c.sdpFmtpLine ?? ''}`));
}

async function loopback() {
  const mic = q.get('mic') ?? 'tone';
  const codec = q.get('codec') ?? 'h264';
  const simulcast = (q.get('simulcast') ?? '1') === '1';
  const cycle = q.get('cycle') ?? 'none';
  const a = new RTCPeerConnection({ bundlePolicy: 'max-bundle' });
  const b = new RTCPeerConnection({ bundlePolicy: 'max-bundle' });
  // ssrc=1 : candidats retenus jusqu'à une seconde offre, qui porte alors a=ssrc
  // (comme les offres d'un SFU) avant l'arrivée du premier paquet.
  let hold = q.get('ssrc') === '1';
  const held: (() => void)[] = [];
  const relay = (to: RTCPeerConnection) => (e: RTCPeerConnectionIceEvent) => {
    if (!e.candidate) return;
    const add = () => void to.addIceCandidate(e.candidate!).catch((x) => log('ice', String(x)));
    hold ? held.push(add) : add();
  };
  a.onicecandidate = relay(b);
  b.onicecandidate = relay(a);
  const got: MediaStreamTrack[] = [];
  b.ontrack = (e) => got.push(e.track);
  // dc=first (livekit-client, éditeur) | last (après les médias) | none
  const dc = q.get('dc') ?? 'first';
  const channels = () => {
    a.createDataChannel('_reliable');
    a.createDataChannel('_lossy', { ordered: false, maxRetransmits: 0 });
  };
  if (dc === 'first') channels();
  const negotiate = async (label: string) => {
    log(`négociation ${label}`);
    const offer = await a.createOffer();
    await a.setLocalDescription(offer);
    await b.setRemoteDescription(offer);
    const answer = await b.createAnswer();
    await b.setLocalDescription(answer);
    await a.setRemoteDescription(answer);
    const brief = (sdp: string) => sdp.split('\r\n').filter((l) => /^(m=|a=mid|a=sendonly|a=recvonly|a=inactive|a=rtpmap:(96|97) )/.test(l)).map((l) => l.replace(/( \d+){8,}$/, ' …')).join(' | ');
    log(`offre ${label}`, brief(offer.sdp!));
    log(`ssrc ${label}`, offer.sdp!.split('\r\n').filter((l) => /^(a=ssrc|a=msid|a=extmap:.*mid)/.test(l)).slice(0, 8));
    log(`réponse ${label}`, brief(answer.sdp!));
  };
  await negotiate('données');
  const prefer = (tr: RTCRtpTransceiver, mime: string) => {
    const caps = RTCRtpSender.getCapabilities(tr.sender.track!.kind)!.codecs;
    const chosen = caps.filter((c) => c.mimeType.toLowerCase() === mime);
    if (chosen.length) tr.setCodecPreferences([...chosen, ...caps.filter((c) => !chosen.includes(c))]);
  };
  const addAudio = async () => {
    const track = await microphone(mic);
    const tr = a.addTransceiver(track, { direction: 'sendonly', streams: [new MediaStream([track])] });
    await negotiate('audio');
    return tr;
  };
  const addVideo = async () => {
    // cam=canvas : image synthétique, pour isoler l'encodeur de la webcam.
    const cam = q.get('cam') === 'canvas'
      ? canvasStream()
      : await navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720 } });
    const track = cam.getVideoTracks()[0]!;
    const tr = a.addTransceiver(track, {
      direction: 'sendonly',
      streams: [new MediaStream([track])],
      sendEncodings: simulcast
        ? [{ rid: 'q', scaleResolutionDownBy: 4 }, { rid: 'h', scaleResolutionDownBy: 2 }, { rid: 'f' }]
        : [{}],
    });
    prefer(tr, `video/${codec}`);
    await negotiate('vidéo');
    return tr;
  };
  const order = q.get('order') ?? 'audio,video';
  const trs: Record<string, RTCRtpTransceiver> = {};
  for (const kind of order.split(',')) trs[kind] = kind === 'audio' ? await addAudio() : await addVideo();
  if (hold) {
    await negotiate('avec ssrc');
    hold = false;
    held.forEach((add) => add());
  }
  if (dc === 'last') {
    channels();
    await negotiate('données après médias');
  }
  await sleep(4000);
  log('ice', [a.iceConnectionState, a.connectionState, b.connectionState]);
  log('envoi', await summary(a));
  log('réception', await summary(b));
  if (cycle === 'replace') {
    for (const kind of Object.keys(trs)) {
      const track = kind === 'audio' ? await microphone(mic) : canvasStream().getVideoTracks()[0]!;
      await trs[kind]!.sender.replaceTrack(track);
    }
    await sleep(3000);
    log('envoi après cycle', await summary(a));
    log('réception après cycle', await summary(b));
  } else if (cycle !== 'none') {
    for (const kind of Object.keys(trs)) {
      a.removeTrack(trs[kind]!.sender);
      await negotiate(`retrait ${kind}`);
      trs[kind] = kind === 'audio' ? await addAudio() : await addVideo();
    }
    await sleep(3000);
    log('envoi après cycle', await summary(a));
    log('réception après cycle', await summary(b));
  }
  a.close();
  b.close();
}

// close() pendant des getStats() en vol : fige le thread principal sans correctif.
async function closeUnderStats() {
  const video = canvasStream().getVideoTracks()[0]!;
  for (let i = 1; i <= 40; i++) {
    const a = new RTCPeerConnection();
    const b = new RTCPeerConnection();
    a.onicecandidate = (e) => e.candidate && b.addIceCandidate(e.candidate).catch(() => {});
    b.onicecandidate = (e) => e.candidate && a.addIceCandidate(e.candidate).catch(() => {});
    a.createDataChannel('d');
    a.addTransceiver(video.clone(), { direction: 'sendonly' });
    await a.setLocalDescription(await a.createOffer());
    await b.setRemoteDescription(a.localDescription!);
    await b.setLocalDescription(await b.createAnswer());
    await a.setRemoteDescription(b.localDescription!);
    log('négocié', i);
    await sleep(300);
    for (let n = 0; n < Number(q.get('n') ?? 20); n++) {
      void a.getStats().catch(() => {});
      void b.getStats().catch(() => {});
    }
    // Laisse le temps à webrtcbin d'entamer les réponses avant de fermer.
    await new Promise((r) => setTimeout(r, i % 4));
    log('avant close', i);
    if (!q.has('keep')) a.close();
    if (!q.has('keep')) b.close();
    log('fermeture', i);
  }
  await sleep(1000);
}

(scenario === 'capture' ? capture() : scenario === 'close' ? closeUnderStats() : loopback())
  .catch((e) => log('ÉCHEC', `${e?.name}: ${e?.message}`))
  .finally(() => log('FIN'));
