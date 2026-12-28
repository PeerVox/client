// Moteur vocal natif. Sans « appel » : combien d'images par seconde arrivent jusqu'à l'écran de WebKitGTK ?
// appel=N : un vrai appel dans le salon N avec le NativeRoom de l'application, face à call.html?who=peer.
// À lancer par moteur.py, avec CAMERA, MICRO et SORTIE (descriptions GStreamer) pour ne jamais ouvrir le vrai matériel.
import { RoomEvent, Track } from 'livekit-client';
import { EngineLink } from '../../src/nativeVoice/engine';
import { NativeRoom } from '../../src/nativeVoice/room';
import { showFrames } from '../../src/nativeVoice/view';

const params = new URLSearchParams(location.search);
const log = (m: string) => (window as any).webkit?.messageHandlers?.log?.postMessage(m);

async function run() {
  if (params.has('appel')) return call(Number(params.get('appel')));
  const link = await EngineLink.open(params.get('moteur')!);
  link.on((e) => e.ev !== 'levels' && log(`événement ${JSON.stringify(e)}`));
  const views = (params.get('vues') ?? '1280x720').split(',');
  const capture = await link.request<{ capture: number; width: number; height: number }>('camera', {
    width: 1920, height: 1080, fps: 60,
  });
  log(`caméra ${JSON.stringify(capture)}`);
  const counts = views.map(() => 0);
  const last = views.map(() => '');
  const canvases = views.map((size, i) => {
    const [w, h] = size.split('x').map(Number);
    const canvas = document.body.appendChild(document.createElement('canvas'));
    canvas.style.cssText = `width:${w}px;height:${h}px`;
    showFrames(link, { capture: capture.capture }, canvas, (fw, fh) => {
      counts[i]!++;
      last[i] = `${fw}x${fh}`;
    });
    return canvas;
  });
  for (let n = 0; n < 3; n++) {
    counts.fill(0);
    const t = performance.now();
    let ticks = 0;
    const timer = setInterval(() => ticks++, 10);
    await new Promise((r) => setTimeout(r, 3000));
    clearInterval(timer);
    const s = (performance.now() - t) / 1000;
    log(views.map((v, i) => `${v} : ${(counts[i]! / s).toFixed(1)} i/s en ${last[i]}`).join(' | ') + ` ; page disponible ${Math.round((ticks / s))} %`);
  }
  const probe = canvases[0]!.getContext('2d')!.getImageData(0, 0, canvases[0]!.width, canvases[0]!.height).data;
  const at = (x: number) => { const i = ((canvases[0]!.height >> 2) * canvases[0]!.width + Math.floor(canvases[0]!.width * x)) * 4; return [...probe.slice(i, i + 3)].join(','); };
  log(`couleurs ${[0.02, 0.2, 0.35, 0.5, 0.65, 0.8, 0.95].map(at).join(' ')}`);
}
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function call(n: number) {
  const link = await EngineLink.open(params.get('moteur')!);
  const config = await (await fetch('./config.json')).json();
  const room = new NativeRoom(link);
  const t0 = performance.now();
  const say = (m: string) => log(`[${((performance.now() - t0) / 1000).toFixed(1)}s] ${m}`);
  let levels = '';
  link.on((e) => {
    if (e.ev === 'levels') levels = `micro ${e.mic.toFixed(0)} dB ${e.active ? 'voix' : 'silence'}, distants ${JSON.stringify(e.remote)}`;
    if (e.ev === 'audio_error' || e.ev === 'disconnected' || e.ev === 'closed') say(JSON.stringify(e));
  });
  const views: HTMLVideoElement[] = [];
  const mine = (publication: any) => show(publication.track, `moi ${publication.source}`);
  const show = (track: any, name: string) => {
    const video = document.body.appendChild(document.createElement('video'));
    video.dataset.nom = name;
    video.style.cssText = 'width:320px;height:180px';
    track.attach(video);
    views.push(video);
  };
  room.on(RoomEvent.TrackPublished, (p: any) => p.setSubscribed(true));
  room.on(RoomEvent.TrackSubscribed, (track: any, p: any) => {
    say(`reçu ${p.source}`);
    if (track.kind === 'audio') track.mediaStreamTrack.setGain(1);
    else show(track, p.source);
  });
  room.on(RoomEvent.LocalTrackPublished, mine);
  for (const e of [RoomEvent.LocalTrackUnpublished, RoomEvent.TrackUnsubscribed, RoomEvent.ConnectionStateChanged, RoomEvent.Disconnected]) room.on(e, (x: any) => say(`${e} ${x?.source ?? (typeof x === 'object' ? '' : x)}`));
  const pixel = (c: HTMLCanvasElement) => [...c.getContext('2d')!.getImageData(c.width >> 1, c.height >> 1, 1, 1).data].slice(0, 3).join(',');
  const report = (label: string) => {
    const seen = views.flatMap((v) => {
      const c = v.nextElementSibling as HTMLCanvasElement | null;
      return c?.dataset?.nativeVideo ? [`${v.dataset.nom} ${c.width}x${c.height} rgb(${pixel(c)})`] : [];
    });
    say(`${label} : ${levels} ; ${seen.join(' ; ') || 'aucune image'}`);
  };
  await room.connect(config.url, config.rooms[n].subscriber);
  room.remoteParticipants.forEach((p) => p.trackPublications.forEach((pub) => pub.setSubscribed(true)));
  await room.localParticipant.setMicrophoneEnabled(true);
  await sleep(3000); report('1 micro');
  if (params.get('ecoute') === '1') { // recevoir seulement
    for (const i of [1, 2, 3]) { await sleep(3000); report(`écoute ${i}`); }
    return room.disconnect();
  }
  const camera = () => room.localParticipant.setCameraEnabled(true, { resolution: { width: 1280, height: 720, frameRate: 30 } }, { name: 'camera', videoEncoding: { maxBitrate: 2_000_000, maxFramerate: 30 } });
  const screen = async () => {
    const stream = await room.openScreen({ width: 1920, height: 1080, frameRate: 60 });
    await room.localParticipant.publishTrack(stream.getVideoTracks()[0]!, { source: Track.Source.ScreenShare, screenShareEncoding: { maxBitrate: 8_000_000, maxFramerate: 60 } });
  };
  const stop = async (source: Track.Source) => { await room.localParticipant.unpublishTrack(room.localParticipant.getTrackPublication(source)!.track!); };
  await camera(); await sleep(3000); report('2 +caméra');
  if (params.get('pause') === '1') {
    const publication = room.localParticipant.getTrackPublication(Track.Source.Camera)!;
    for (const on of [true, false, true, false]) {
      await (on ? publication.mute() : publication.unmute());
      await sleep(4000); report(on ? 'caméra en pause' : 'caméra reprise');
    }
    return room.disconnect();
  }
  await screen(); await sleep(4000); report('3 +partage');
  await room.setEncoding(Track.Source.ScreenShare, 3_000_000, 30);
  await stop(Track.Source.Camera); await sleep(2500); report('4 -caméra');
  const cam = await camera(); await sleep(2500); report('5 +caméra');
  await cam!.mute(); await sleep(1500); report('6 caméra en pause'); await cam!.unmute(); await sleep(2500); report('7 caméra reprise');
  await stop(Track.Source.ScreenShare); await sleep(1500); await screen(); await sleep(3000); report('8 partage relancé');
  await room.localParticipant.setMicrophoneEnabled(false); await sleep(1500); report('9 micro coupé');
  await room.localParticipant.setMicrophoneEnabled(true); await sleep(1500); report('10 micro remis');
  // reco=1 (moteur compilé avec --features banc) : reprise du signal, puis reconnexion complète.
  for (const full of params.get('reco') === '1' ? [false, true] : []) {
    await link.request('simulate', { full });
    await sleep(7000); report(full ? '12 reconnexion complète' : '11 signal repris');
  }
  await room.disconnect(); say('déconnecté');
}
run().catch((e) => log(`ÉCHEC ${e} ${e?.stack}`)).finally(() => log('FIN'));
