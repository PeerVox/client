import { describe, it, expect, vi, beforeEach } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

import { redactSecrets, describeUnknown, logDiagnostic, installDiagnostics, resetDiagnostics } from './diagnostics';

describe('redactSecrets', () => {
  it('masque les clés sensibles', () => {
    expect(redactSecrets({ username: 'alice', credential: 'secret', urls: 'turn:host' })).toEqual({
      username: '[redacted]',
      credential: '[redacted]',
      urls: 'turn:host',
    });
  });

  it('masque les JWT', () => {
    const jwt = 'eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0fQ.abc';
    expect(redactSecrets(jwt)).toBe('[jwt]');
  });

  it('masque les paramètres token dans une URL', () => {
    expect(redactSecrets('https://x.example/livekit?token=abc123')).toBe('https://x.example/livekit?token=[redacted]');
  });

  it('traverse les tableaux et objets imbriqués', () => {
    expect(redactSecrets([{ urls: 'turn:host', credential: 'c' }])).toEqual([
      { urls: 'turn:host', credential: '[redacted]' },
    ]);
  });

  it('laisse les valeurs non sensibles intactes', () => {
    expect(redactSecrets({ message: 'boom', count: 3 })).toEqual({ message: 'boom', count: 3 });
  });

  it('préserve null et les primitifs', () => {
    expect(redactSecrets(null)).toBeNull();
    expect(redactSecrets(42)).toBe(42);
    expect(redactSecrets(true)).toBe(true);
  });
});

describe('describeUnknown', () => {
  it('formate les Error', () => {
    expect(describeUnknown(new TypeError('bad url'))).toBe('TypeError: bad url');
  });

  it('laisse les chaînes telles quelles', () => {
    expect(describeUnknown('boom')).toBe('boom');
  });

  it('sérialise les objets', () => {
    expect(describeUnknown({ a: 1 })).toBe('{"a":1}');
  });

  it('convertit null/undefined', () => {
    expect(describeUnknown(null)).toBe('null');
    expect(describeUnknown(undefined)).toBe('undefined');
  });
});

describe('logDiagnostic', () => {
  beforeEach(() => {
    invoke.mockReset();
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it('no-op hors Tauri', () => {
    logDiagnostic('onerror', 'boom');
    expect(invoke).not.toHaveBeenCalled();
  });

  it('envoie une entrée redactée dans Tauri', () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(undefined);
    logDiagnostic('rtc', 'config', { iceServers: [{ credential: 'secret' }] });
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', {
      entry: {
        ts: expect.any(String),
        source: 'rtc',
        message: 'config',
        detail: { iceServers: [{ credential: '[redacted]' }] },
      },
    });
  });

  it('redacte le message lui-même', () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(undefined);
    logDiagnostic('rtc', 'failed with token=abc');
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', {
      entry: expect.objectContaining({ message: 'failed with token=[redacted]' }),
    });
  });

  it('ne propage pas une erreur d envoi', async () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockRejectedValue(new Error('ipc down'));
    expect(() => logDiagnostic('rtc', 'boom')).not.toThrow();
    await Promise.resolve();
  });
});

describe('installDiagnostics', () => {
  beforeEach(() => {
    invoke.mockReset();
    delete (window as Record<string, unknown>).__TAURI_INTERNALS__;
    resetDiagnostics();
  });

  it('patch console.error en préservant l appel original', () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(undefined);
    const spy = vi.spyOn(console, 'error');
    installDiagnostics();
    console.error('boom', new Error('x'));
    expect(spy).toHaveBeenCalled();
    expect(invoke).toHaveBeenCalledWith('diagnostics_log', expect.objectContaining({
      entry: expect.objectContaining({ source: 'console.error' }),
    }));
    resetDiagnostics();
    spy.mockRestore();
  });

  it('est idempotent', () => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invoke.mockResolvedValue(undefined);
    installDiagnostics();
    installDiagnostics();
    // Une seule instance de patch : console.error appelle l original une fois.
    const spy = vi.spyOn(console, 'error');
    console.error('x');
    expect(spy).toHaveBeenCalledTimes(1);
    resetDiagnostics();
    spy.mockRestore();
  });
});