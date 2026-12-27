import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const WEBKIT_GTK = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/60.5 Safari/605.1.15';
const CHROME = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36';

const nativeOffer = vi.fn(async (_options?: RTCOfferOptions) => ({ type: 'offer' as const, sdp: '' }));

function stubPeerConnection() {
  class FakePeerConnection extends EventTarget {
    connectionState: RTCPeerConnectionState = 'new';
    remoteDescription: { type: string } | null = null;
    addTransceiver() { return {}; }
    createOffer(options?: RTCOfferOptions) { return nativeOffer(options); }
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
