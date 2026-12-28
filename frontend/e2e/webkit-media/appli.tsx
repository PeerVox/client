// Le code d'appel de l'application (useLiveKit, boutons, tuiles, sons) avec le moteur natif, face à
// call.html?who=peer&video=vp9. Seuls le shell Tauri et le serveur d'instance sont simulés. À lancer comme moteur.ts.
import type { Room } from 'livekit-client';

const params = new URLSearchParams(location.search);
const post = (m: string) => (window as any).webkit?.messageHandlers?.log?.postMessage(m);
const t0 = performance.now();
const say = (m: string) => post(`[${((performance.now() - t0) / 1000).toFixed(1)}s] ${m}`);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

(window as any).__TAURI_INTERNALS__ = {
  invoke: async (cmd: string, args: any) => {
    if (cmd === 'voice_engine') return params.get('moteur');
    if (cmd === 'diagnostics_log' && (args.entry.source === 'voice' || args.entry.source === 'rtc-stats')) say(`journal : ${args.entry.message} ${JSON.stringify(args.entry.detail ?? '')}`);
    return null;
  },
  transformCallback: () => 0,
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
};
for (const level of ['error', 'warn'] as const) {
  const native = console[level];
  console[level] = (...a: unknown[]) => { say(`console.${level} ${a.map((x) => (x instanceof Error ? `${x.message} ${x.stack?.split('\n')[0]}` : String(x))).join(' ').slice(0, 260)}`); native(...a); };
}

async function run() {
  const config = await (await fetch('./config.json')).json();
  const fetchReal = window.fetch;
  window.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input instanceof Request ? input.url : input);
    if (/\/livekit\//.test(url)) {
      return new Response(JSON.stringify({ token: config.rooms[Number(params.get('appel'))].subscriber, url: config.url }), { headers: { 'content-type': 'application/json' } });
    }
    return /\/api\//.test(url) ? new Response('{}', { headers: { 'content-type': 'application/json' } }) : fetchReal(input, init);
  }) as typeof fetch;

  const React = await import('react');
  const { createRoot } = await import('react-dom/client');
  const { MemoryRouter } = await import('react-router-dom');
  const { initI18n } = await import('../../src/i18n');
  await Promise.resolve((initI18n as any)()).catch(() => {});
  const live = await import('../../src/hooks/useLiveKit');
  const { useVoiceStore } = await import('../../src/stores/voiceStore');
  const { useUIStore } = await import('../../src/stores/uiStore');
  const { GlobalAudioRenderer } = await import('../../src/components/voice/GlobalAudioRenderer');
  const { VoiceGrid } = await import('../../src/components/voice/VoiceGrid');
  const { ConnectionInfoPopover } = await import('../../src/components/voice/ConnectionInfoPopover');
  const actions = await import('../../src/utils/voiceActions');
  const share = await import('../../src/utils/screenShare');
  const { ensureNativeEngine } = await import('../../src/nativeVoice/session');
  await import('../../src/styles/globals.css');
  await ensureNativeEngine();

  let lk!: ReturnType<typeof live.useLiveKit>;
  class Guard extends React.Component<{ children: React.ReactNode }> {
    componentDidCatch(e: Error) { say(`RENDU ${e.message}`); }
    state = { broken: false };
    static getDerivedStateFromError() { return { broken: true }; }
    render() { return this.state.broken ? null : this.props.children; }
  }
  const Call = () => { lk = live.useLiveKit(); return null; };
  const Grid = () => React.createElement(VoiceGrid, { participants: useVoiceStore((s) => s.participants) });
  const h = React.createElement;
  createRoot(document.getElementById('root')!).render(h(MemoryRouter, null,
    h(Guard, null, h(Call)), h(Guard, null, h(GlobalAudioRenderer)),
    h(Guard, null, h(ConnectionInfoPopover, { open: true, onClose: () => {}, anchorRef: { current: null } })), h(Guard, null, h('div', { style: { flex: 1, display: 'flex' } }, h(Grid)))));
  await sleep(300);

  const store = () => useVoiceStore.getState();
  let toasts = 0;
  const infos = () => say(`infos : ${[...document.querySelectorAll<HTMLElement>('.glass')].map((e) => e.innerText.replace(/\s*\n\s*/g, ' | ')).join(' ## ')}`);
  const report = (label: string) => {
    const s = store();
    const people = s.participants.map((p) => `${p.identity}${p.isLocal ? '(moi)' : ''}:${[p.isCameraOn && (p.isCameraPaused ? 'cam-pause' : p.videoTrack ? 'cam' : 'cam-sans-piste'), p.isScreenSharing && (p.screenTrack ? 'écran' : 'écran-sans-piste'), p.isMuted && 'muet', s.speakingParticipantIds.has(p.identity) && 'parle'].filter(Boolean).join('+')}`);
    const canvases = [...document.querySelectorAll<HTMLCanvasElement>('canvas[data-native-video]')].map((c) => {
      const box = c.getBoundingClientRect();
      const px = c.width ? [...c.getContext('2d')!.getImageData(c.width >> 1, c.height >> 1, 1, 1).data].slice(0, 3).join(',') : '-';
      return `${c.dataset.nativeVideo!.slice(0, 9)} ${c.width}x${c.height} dans ${Math.round(box.width)}x${Math.round(box.height)} rgb(${px})`;
    });
    const all = (useUIStore.getState() as any).toasts ?? [];
    say(`${label} : ${s.voiceConnectionStatus} ; ${people.join(' ')} ; ${canvases.join(' ; ') || 'aucune vidéo'}${all.length > toasts ? ` ; MESSAGES ${all.slice(toasts).map((t: any) => t.message).join(' / ')}` : ''}`);
    toasts = all.length;
  };

  useVoiceStore.setState({ currentVoiceChannelId: 'salon', isMuted: false, isDeafened: false });
  await lk.connect('salon');
  await sleep(2500); report('1 connecté');
  const room = live.getActiveRoom() as Room;
  const peer = store().participants.find((p) => !p.isLocal);
  if (peer) { live.setStreamSubscription(room, peer.identity, true); store().watchStream(peer.userId); }
  await sleep(2500); report('2 partage distant regardé');
  await actions.handleCameraAction(); await sleep(2500); report('3 caméra');
  const stream = await share.stageScreenCapture();
  await share.applyStagedCaptureConfig(stream);
  say(`partage publié : ${await share.publishScreenShare(room, stream)}`);
  await sleep(3000); report('4 partage'); infos();
  store().setScreenShareConfig({ height: 720, fps: 30 }); await sleep(2500); report('5 qualité 720p30');
  store().toggleMic(); await sleep(1200); report('6 micro coupé');
  store().toggleMic(); await sleep(1200); report('7 micro remis');
  store().toggleDeafen(); await sleep(1500); report('8 sourdine');
  store().toggleDeafen(); await sleep(1500); report('9 sourdine levée');
  await actions.handleCameraPauseAction(true); await sleep(1200); report('10 caméra en pause');
  await actions.handleCameraPauseAction(false); await sleep(2500); report('11 caméra reprise');
  await actions.handleScreenShareAction(); await sleep(1500); report('12 partage arrêté');
  await actions.handleCameraAction(); await sleep(1500); report('13 caméra coupée'); infos();
  await lk.disconnect(); await sleep(800); report('14 quitté');
  await lk.connect('salon'); await sleep(2500); report('15 revenu');
  await lk.disconnect();
}
run().catch((e) => say(`ÉCHEC ${e} ${e?.stack}`)).finally(() => post('FIN'));
