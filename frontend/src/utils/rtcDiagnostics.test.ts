import { describe, it, expect, vi, beforeEach } from 'vitest';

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
  beforeEach(() => {
    invoke.mockReset();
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
});