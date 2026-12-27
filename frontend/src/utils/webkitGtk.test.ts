import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const WEBKIT_GTK = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15';
const CHROME = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36';

const nativeOffer = vi.fn(async (_options?: RTCOfferOptions) => ({ type: 'offer' as const, sdp: '' }));

function stubPeerConnection() {
  class FakePeerConnection extends EventTarget {
    connectionState: RTCPeerConnectionState = 'new';
    remoteDescription: { type: string } | null = null;
    channels: { label: string; init?: RTCDataChannelInit; readyState: string }[] = [];
    addTransceiver() { return {}; }
    createOffer(options?: RTCOfferOptions) { return nativeOffer(options); }
    createDataChannel(label: string, init?: RTCDataChannelInit) {
      const channel = { label, init, readyState: 'open' };
      this.channels.push(channel);
      return channel;
    }
    become(state: RTCPeerConnectionState) {
      this.connectionState = state;
      this.dispatchEvent(new Event('connectionstatechange'));
    }
  }
  vi.stubGlobal('RTCPeerConnection', FakePeerConnection);
  return FakePeerConnection;
}

/** Module neuf à chaque test : l'installation est mémorisée. */
async function install(userAgent: string) {
  vi.stubGlobal('navigator', { userAgent });
  const Fake = stubPeerConnection();
  const { installWebKitGtkWorkarounds } = await import('./webkitGtk');
  installWebKitGtkWorkarounds();
  return new Fake();
}

describe('offres pendant l’établissement de la connexion (WebKitGTK)', () => {
  beforeEach(() => {
    vi.resetModules();
    vi.useFakeTimers();
    nativeOffer.mockClear();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('envoie la première offre sans attendre', async () => {
    const pc = await install(WEBKIT_GTK);
    await pc.createOffer();
    expect(nativeOffer).toHaveBeenCalledOnce();
  });

  it.each(['connected', 'failed', 'closed'] as const)('retient la suivante jusqu’à l’état %s', async (state) => {
    const pc = await install(WEBKIT_GTK);
    pc.remoteDescription = { type: 'answer' };
    pc.become('connecting');
    const offer = pc.createOffer();
    await vi.advanceTimersByTimeAsync(1000);
    expect(nativeOffer).not.toHaveBeenCalled();
    pc.become(state);
    await offer;
    expect(nativeOffer).toHaveBeenCalledOnce();
  });

  it('n’attend pas indéfiniment', async () => {
    const pc = await install(WEBKIT_GTK);
    pc.remoteDescription = { type: 'answer' };
    pc.become('connecting');
    const offer = pc.createOffer();
    await vi.advanceTimersByTimeAsync(8000);
    await offer;
    expect(nativeOffer).toHaveBeenCalledOnce();
  });

  it('laisse passer un redémarrage ICE et ne touche pas aux autres navigateurs', async () => {
    const restart = await install(WEBKIT_GTK);
    restart.remoteDescription = { type: 'answer' };
    restart.become('connecting');
    await restart.createOffer({ iceRestart: true });
    expect(nativeOffer).toHaveBeenLastCalledWith({ iceRestart: true });

    vi.resetModules();
    const chrome = await install(CHROME);
    chrome.remoteDescription = { type: 'answer' };
    chrome.become('connecting');
    await chrome.createOffer();
    expect(nativeOffer).toHaveBeenCalledTimes(2);
  });
});

describe('canaux de données fermés (WebKitGTK)', () => {
  beforeEach(() => { vi.resetModules(); });
  afterEach(() => { vi.unstubAllGlobals(); });

  it('rouvre un canal avant l’offre quand tous sont fermés, une seule fois', async () => {
    const pc = await install(WEBKIT_GTK);
    pc.createDataChannel('_lossy');
    pc.createDataChannel('_reliable');
    pc.channels[0]!.readyState = 'closed';
    await pc.createOffer();
    expect(pc.channels).toHaveLength(2);
    pc.channels[1]!.readyState = 'closed';
    await pc.createOffer({ iceRestart: true });
    await pc.createOffer();
    expect(pc.channels.map((c) => c.label)).toEqual(['_lossy', '_reliable', '_webkitgtk']);
    expect(pc.channels[2]!.init).toEqual({ negotiated: true, id: 1023 });
  });

  it('n’ajoute rien sans canal, ni sur un autre navigateur', async () => {
    const empty = await install(WEBKIT_GTK);
    await empty.createOffer();
    expect(empty.channels).toHaveLength(0);
    vi.resetModules();
    const chrome = await install(CHROME);
    chrome.createDataChannel('_lossy');
    chrome.channels[0]!.readyState = 'closed';
    await chrome.createOffer();
    expect(chrome.channels).toHaveLength(1);
  });
});

describe('reprise du signal (WebKitGTK)', () => {
  beforeEach(() => { vi.resetModules(); });
  afterEach(() => { vi.unstubAllGlobals(); });

  async function engineFor(userAgent: string) {
    await install(userAgent);
    const { disableSignalResume } = await import('./webkitGtk');
    const engine: { clientConfiguration?: { resumeConnection?: number; video?: string } } = {};
    disableSignalResume({ engine } as never);
    return engine;
  }

  it('impose la reconnexion complète, même quand une connexion réécrit le réglage', async () => {
    const engine = await engineFor(WEBKIT_GTK);
    expect(engine.clientConfiguration?.resumeConnection).toBe(1);
    engine.clientConfiguration = { resumeConnection: 2, video: 'x' };
    expect(engine.clientConfiguration).toEqual({ resumeConnection: 1, video: 'x' });
    engine.clientConfiguration = undefined;
    expect(engine.clientConfiguration).toEqual({ resumeConnection: 1 });
  });

  it('laisse les autres navigateurs reprendre', async () => {
    expect((await engineFor(CHROME)).clientConfiguration).toBeUndefined();
  });

  it('vise les noms réels du SDK LiveKit', async () => {
    const { Room } = await import('livekit-client');
    const engine = (new Room() as unknown as { engine: object }).engine;
    expect(engine).toBeDefined();
    expect(String((engine as { attemptReconnect: unknown }).attemptReconnect)).toContain('clientConfiguration');
  });
});
