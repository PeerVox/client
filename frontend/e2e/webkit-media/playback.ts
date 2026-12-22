// Que sort-il réellement vers la carte son pour une piste WebRTC distante ?
// À lancer avec PULSE_SINK=<sortie virtuelle> et à mesurer sur son moniteur.
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { AudioManager } from '../../src/audio/AudioManager';
import { useAudioTrackPlayer } from '../../src/hooks/useAudioTrackPlayer';

const mode = new URLSearchParams(location.search).get('mode') ?? 'app';
const log = (m: string) => (window as any).webkit?.messageHandlers?.log?.postMessage(m);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function remoteTone(): Promise<MediaStreamTrack> {
  const ctx = new AudioContext();
  await ctx.resume();
  const dest = ctx.createMediaStreamDestination();
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  gain.gain.value = 0.3;
  osc.connect(gain).connect(dest);
  osc.start();
  const a = new RTCPeerConnection();
  const b = new RTCPeerConnection();
  a.onicecandidate = (e) => e.candidate && void b.addIceCandidate(e.candidate);
  b.onicecandidate = (e) => e.candidate && void a.addIceCandidate(e.candidate);
  const remote = new Promise<MediaStreamTrack>((resolve) => (b.ontrack = (e) => resolve(e.track)));
  a.addTrack(dest.stream.getAudioTracks()[0]!, dest.stream);
  await a.setLocalDescription(await a.createOffer());
  await b.setRemoteDescription(a.localDescription!);
  await b.setLocalDescription(await b.createAnswer());
  await a.setRemoteDescription(b.localDescription!);
  return remote;
}

async function run() {
  if (mode === 'local') {
    // Contrôle : Web Audio sans WebRTC, via la sortie maître de l'application.
    const manager = AudioManager.getInstance();
    const ctx = manager.ensureContext();
    await ctx.resume();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    gain.gain.value = 0.3;
    osc.connect(gain).connect(manager.getMasterOutput());
    osc.start();
    log('LECTURE');
    return sleep(8000);
  }
  const track = await remoteTone();
  // hook : le code de l'application (useAudioTrackPlayer), tel quel.
  if (mode === 'hook' || mode === 'hook-muted') {
    const Player = () => {
      const ref = useAudioTrackPlayer({ track, volume: 1, muted: mode === 'hook-muted' });
      return createElement('audio', { ref, autoPlay: true });
    };
    createRoot(document.body.appendChild(document.createElement('div'))).render(createElement(Player));
    log('LECTURE');
    return sleep(8000);
  }
  // element+analyser : élément audio, puis un analyseur Web Audio sur la même
  // piste, comme le fait SpeakingDetector dans l'application.
  if (mode === 'element+analyser') {
    const player = document.body.appendChild(document.createElement('audio'));
    player.srcObject = new MediaStream([track]);
    await player.play();
    const ctx = AudioManager.getInstance().ensureContext();
    await ctx.resume();
    ctx.createMediaStreamSource(new MediaStream([track])).connect(ctx.createAnalyser());
    log('LECTURE');
    return sleep(8000);
  }
  // analyser-first : l'ordre réel de l'application (détecteur de parole d'abord,
  // puis le rendu React de useAudioTrackPlayer).
  if (mode === 'analyser-first') {
    const ctx = AudioManager.getInstance().ensureContext();
    await ctx.resume();
    ctx.createMediaStreamSource(new MediaStream([track])).connect(ctx.createAnalyser());
    await sleep(100);
    const player = document.body.appendChild(document.createElement('audio'));
    player.srcObject = new MediaStream([track]);
    await player.play();
    log('LECTURE');
    return sleep(8000);
  }
  const el = document.createElement('audio');
  el.autoplay = true;
  document.body.appendChild(el);
  // app     : useAudioTrackPlayer (élément muet + Web Audio)
  // webaudio: Web Audio seul          element : élément <audio> seul
  if (mode !== 'webaudio') {
    el.srcObject = new MediaStream([track]);
    el.muted = mode === 'app';
    el.volume = mode === 'app' ? 0 : 1;
    await el.play().catch((e) => log(`play refusé ${e.name}`));
  }
  if (mode !== 'element') {
    const manager = AudioManager.getInstance();
    const ctx = manager.ensureContext();
    await ctx.resume();
    ctx.createMediaStreamSource(new MediaStream([track])).connect(manager.getMasterOutput());
    log(`contexte ${ctx.state} ${ctx.sampleRate}`);
  }
  log('LECTURE');
  await sleep(8000);
}
run().catch((e) => log(`ÉCHEC ${e}`)).finally(() => log('FIN'));
