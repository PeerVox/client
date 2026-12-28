import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

import { installRtcDiagnostics, resetRtcDiagnostics } from './rtcDiagnostics';

class FakePeerConnection {
  constructor(config?: RTCConfiguration) {
    if (config?.iceServers) {
      for (const server of config.iceServers) {
        const urls = Array.isArray(server.urls) ? server.urls : [server.urls];
        for (const url of urls) {
          if (url.startsWith('turn:') || url.startsWith('turns:')) {
            if (!server.username || !server.credential) {
              throw new DOMException(
                'TURN/TURNS server requires both username and credential',
                'InvalidAccessError',
              );
            }
          }
        }
      }
    }
  }
}

FakePeerConnection.prototype.addTransceiver = function addTransceiver() {};

function setupTauri(): void {
  (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  invoke.mockResolvedValue(undefined);
}

describe('installRtcDiagnostics', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.restoreAllMocks();
    resetRtcDiagnostics();
  });

  beforeEach(() => {
    invoke.mockReset();
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Windows NT 10.0 Chrome/120');
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
    (window as Record<string, unknown>).RTCPeerConnection = FakePeerConnection;
    resetRtcDiagnostics();
  });

  it('installe le wrapper même hors Tauri (le correctif s applique partout)', () => {
    installRtcDiagnostics();
    expect(window.RTCPeerConnection).not.toBe(FakePeerConnection);
    expect(invoke).not.toHaveBeenCalled();
    resetRtcDiagnostics();
  });

  it('remplace window.RTCPeerConnection en Tauri', () => {
    setupTauri();
    installRtcDiagnostics();
    expect(window.RTCPeerConnection).not.toBe(FakePeerConnection);
    resetRtcDiagnostics();
    expect(window.RTCPeerConnection).toBe(FakePeerConnection);
  });

  it('préserve le prototype (isBrowserSupported)', () => {
    setupTauri();
    installRtcDiagnostics();
    expect('addTransceiver' in (window.RTCPeerConnection as { prototype: object }).prototype).toBe(true);
    resetRtcDiagnostics();
  });

  it('est idempotent', () => {
    setupTauri();
    installRtcDiagnostics();
    const first = window.RTCPeerConnection;
    installRtcDiagnostics();
    expect(window.RTCPeerConnection).toBe(first);
    resetRtcDiagnostics();
  });

  it('sanitise une TURN URL invalide avant la construction', () => {
    setupTauri();
    installRtcDiagnostics();
    const pc = new window.RTCPeerConnection({
      iceServers: [{ urls: 'turn:host:3478?a=1?transport=tcp', username: 'u', credential: 'c' }],
    });
    expect(pc).toBeInstanceOf(FakePeerConnection);
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', expect.objectContaining({
      entry: expect.objectContaining({ source: 'rtc', message: 'config avant traitement' }),
    }));
    resetRtcDiagnostics();
  });

  it('journalise la config après traitement', () => {
    setupTauri();
    installRtcDiagnostics();
    new window.RTCPeerConnection({
      iceServers: [{ urls: 'turn:host:3478?a=1?transport=tcp', username: 'u', credential: 'c' }],
    });
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', expect.objectContaining({
      entry: expect.objectContaining({ source: 'rtc', message: 'config après traitement' }),
    }));
    resetRtcDiagnostics();
  });

  it('redacte les identifiants dans les logs', () => {
    setupTauri();
    installRtcDiagnostics();
    new window.RTCPeerConnection({
      iceServers: [{ urls: 'turn:host:3478', username: 'alice', credential: 'secret' }],
    });
    const calls = invoke.mock.calls.filter((c) => (c[1] as { entry?: { source?: string } })?.entry?.source === 'rtc');
    for (const call of calls) {
      const detail = JSON.stringify((call[1] as { entry: { detail?: unknown } }).entry.detail);
      expect(detail).not.toContain('secret');
      expect(detail).toContain('[redacted]');
    }
    resetRtcDiagnostics();
  });

  it('capture et re-lève une erreur du constructeur natif', () => {
    setupTauri();
    installRtcDiagnostics();
    expect(() => new window.RTCPeerConnection({
      iceServers: [{ urls: 'turn:host:3478' }],
    })).toThrow();
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', expect.objectContaining({
      entry: expect.objectContaining({ source: 'rtc', message: 'erreur constructeur RTCPeerConnection' }),
    }));
    resetRtcDiagnostics();
  });

  it('journalise une config sans iceServers', () => {
    setupTauri();
    installRtcDiagnostics();
    new window.RTCPeerConnection({ iceTransportPolicy: 'all' });
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', expect.objectContaining({
      entry: expect.objectContaining({ source: 'rtc', message: 'config sans iceServers' }),
    }));
    resetRtcDiagnostics();
  });

  describe('bundlePolicy (RC29)', () => {
    let received: RTCConfiguration | undefined;
    class RecordingPC {
      constructor(config?: RTCConfiguration) { received = config; }
    }
    function run(ua: string, config?: RTCConfiguration) {
      received = undefined;
      vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(ua);
      (window as Record<string, unknown>).RTCPeerConnection = RecordingPC;
      resetRtcDiagnostics();
      installRtcDiagnostics();
      new window.RTCPeerConnection(config);
      resetRtcDiagnostics();
      vi.restoreAllMocks();
    }

    it('Linux : conserve la politique de chaque connexion lors des mises à jour ICE', () => {
      vi.stubEnv('VITE_WEBKIT_SKIP_TURN', '0');
      const ua = vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('X11 Linux x86_64 AppleWebKit/605.1.15');
      const apply = vi.fn();
      class Peer extends FakePeerConnection {
        setConfiguration(config: RTCConfiguration) { apply(this, config); }
      }
      (window as Record<string, unknown>).RTCPeerConnection = Peer;
      installRtcDiagnostics();
      try {
        const pub = new window.RTCPeerConnection({});
        const sub = new window.RTCPeerConnection({ bundlePolicy: 'max-compat' });
        const update = Object.freeze({ iceServers: [{ urls: 'turn:host?a=1?transport=tcp' }] });
        pub.setConfiguration(update);
        sub.setConfiguration({ bundlePolicy: 'balanced' });
        pub.setConfiguration({ bundlePolicy: 'balanced', iceTransportPolicy: 'relay' });
        expect(apply.mock.calls).toEqual([
          [pub, { bundlePolicy: 'max-bundle', iceServers: [{ urls: 'turn:host' }] }],
          [sub, { bundlePolicy: 'max-compat' }],
          [pub, { bundlePolicy: 'max-bundle', iceTransportPolicy: 'relay' }],
        ]);
      } finally {
        resetRtcDiagnostics();
        ua.mockRestore();
      }
    });

    it('WebKitGTK : ignore setConfiguration une fois la connexion négociée', () => {
      const apply = vi.fn();
      class Peer extends FakePeerConnection {
        localDescription: { type: string } | null = null;
        setConfiguration(config: RTCConfiguration) { apply(config); }
      }
      const calls = (userAgent: string) => {
        const ua = vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(userAgent);
        (window as Record<string, unknown>).RTCPeerConnection = Peer;
        apply.mockClear();
        installRtcDiagnostics();
        try {
          const pc = new window.RTCPeerConnection({});
          pc.setConfiguration({});
          (pc as unknown as Peer).localDescription = { type: 'offer' };
          pc.setConfiguration({});
          return apply.mock.calls.length;
        } finally {
          resetRtcDiagnostics();
          ua.mockRestore();
        }
      };
      expect(calls('X11 Linux x86_64 AppleWebKit/605.1.15')).toBe(1);
      expect(calls('X11 Linux x86_64 AppleWebKit/537.36 Chrome/120')).toBe(2);
    });

    it('WebKitGTK : retire les paramètres TURN et conserve STUN et les identifiants', () => {
      vi.stubEnv('VITE_WEBKIT_SKIP_TURN', '0');
      const auth = { username: 'u', credential: 'c' };
      const config = { iceServers: [{ ...auth, urls: [
        'turn:host:3478?transport=udp', 'turns:host:5349?transport=tcp', 'stun:host',
      ] }] };
      run('X11 Linux x86_64 AppleWebKit/605.1.15', config);
      expect(received?.iceServers).toEqual([{ ...auth, urls: [
        'turn:host:3478', 'turns:host:5349', 'stun:host',
      ] }]);
      run('X11 Linux x86_64 AppleWebKit/537.36 Chrome/120', config);
      expect(received?.iceServers).toEqual(config.iceServers);
    });

    it('WebKitGTK avec VITE_WEBKIT_SKIP_TURN=0 : TURN conservé (URL sanitisées)', () => {
      vi.stubEnv('VITE_WEBKIT_SKIP_TURN', '0');
      run('Linux AppleWebKit/605.1.15', {
        iceServers: [{ urls: ['stun:host', 'turn:host:3478?transport=udp', 'turns:host:5349?a=1?transport=tcp'] }],
      });
      expect(received?.iceServers).toEqual([{ urls: ['stun:host', 'turn:host:3478', 'turns:host:5349'] }]);
    });

    it('WebKitGTK sans TURN par défaut : TURN UDP devient STUN, TURNS retiré', () => {
      vi.stubEnv('VITE_WEBKIT_SKIP_TURN', undefined);
      run('Linux AppleWebKit/605.1.15', {
        iceTransportPolicy: 'relay',
        iceServers: [{ urls: ['stun:host', 'turn:host'] }, { urls: 'turns:host' }],
      });
      expect(received?.iceServers).toEqual([{ urls: ['stun:host', 'stun:host'] }]);
      expect(received?.iceTransportPolicy).toBe('relay');
    });

    it('Linux : max-bundle par défaut', () => {
      run('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15', { iceServers: [] });
      expect(received?.bundlePolicy).toBe('max-bundle');
    });

    it('Linux : respecte un bundlePolicy explicite', () => {
      run('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15', { bundlePolicy: 'balanced' });
      expect(received?.bundlePolicy).toBe('balanced');
    });

    it('Windows/macOS/Android : config inchangée', () => {
      for (const ua of ['Mozilla/5.0 (Windows NT 10.0) Chrome/120', 'Mozilla/5.0 (Macintosh; Intel Mac OS X) AppleWebKit', 'Mozilla/5.0 (Linux; Android 14)']) {
        run(ua, { iceServers: [] });
        expect(received?.bundlePolicy).toBeUndefined();
      }
    });

    it('sans configuration : pas de configuration inventée', () => {
      run('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit', undefined);
      expect(received).toBeUndefined();
    });
  });
});
