import { describe, it, expect } from 'vitest';
import { sanitizeTurnUrl, sanitizeIceServers, sanitizeRtcConfig } from './iceSanitize';

describe('sanitizeTurnUrl', () => {
  it('laisse les URL STUN intactes', () => {
    expect(sanitizeTurnUrl('stun:host:3478')).toBe('stun:host:3478');
    expect(sanitizeTurnUrl('stun:host?foo=bar')).toBe('stun:host?foo=bar');
  });

  it('laisse une URL TURN déjà conforme intacte', () => {
    expect(sanitizeTurnUrl('turn:host:3478?transport=tcp')).toBe('turn:host:3478?transport=tcp');
    expect(sanitizeTurnUrl('turns:host:5349?transport=tcp')).toBe('turns:host:5349?transport=tcp');
    expect(sanitizeTurnUrl('turn:host')).toBe('turn:host');
  });

  it('supprime le ? imbriqué qui déclenche la SyntaxError WebKit', () => {
    // Cas exact du bug : query avec un second ?.
    expect(sanitizeTurnUrl('turn:host?a=1?transport=tcp')).toBe('turn:host?transport=tcp');
    expect(sanitizeTurnUrl('turn:host?transport=tcp?nested=1')).toBe('turn:host?transport=tcp');
  });

  it('rejette une valeur transport invalide en supprimant la query', () => {
    expect(sanitizeTurnUrl('turn:host?transport=tcpx')).toBe('turn:host');
  });

  it('conserve le transport valide et supprime les paramètres supplémentaires', () => {
    expect(sanitizeTurnUrl('turn:host?transport=tcp&foo=bar')).toBe('turn:host?transport=tcp');
  });

  it('supprime une query sans transport', () => {
    expect(sanitizeTurnUrl('turn:host?foo=bar')).toBe('turn:host');
  });

  it('normalise la casse du transport quand la query nest pas conforme', () => {
    // transport=TCP imbriqué → reconstruit en minuscules.
    expect(sanitizeTurnUrl('turn:host?transport=TCP?a=1')).toBe('turn:host?transport=tcp');
  });

  it('retourne une URL imparsable telle quelle', () => {
    expect(sanitizeTurnUrl('turn:::not a url')).toBe('turn:::not a url');
  });

  it('préserve le chemin opaque avec port', () => {
    expect(sanitizeTurnUrl('turn:10.0.0.1:3478?x=1?transport=udp')).toBe('turn:10.0.0.1:3478?transport=udp');
  });
});

describe('sanitizeIceServers', () => {
  it('sanitise chaque URL d un tableau et conserve les identifiants', () => {
    const result = sanitizeIceServers([
      { urls: ['turn:host?a=1?transport=tcp', 'stun:host:3478'], username: 'u', credential: 'c' },
    ]);
    expect(result).toEqual([
      { urls: ['turn:host?transport=tcp', 'stun:host:3478'], username: 'u', credential: 'c' },
    ]);
  });

  it('sanitise une URL unique (chaîne)', () => {
    const result = sanitizeIceServers([{ urls: 'turn:host?a=1?transport=tcp' }]);
    expect(result).toEqual([{ urls: 'turn:host?transport=tcp' }]);
  });

  it('ne touche pas un serveur stun', () => {
    const result = sanitizeIceServers([{ urls: 'stun:host:3478' }]);
    expect(result).toEqual([{ urls: 'stun:host:3478' }]);
  });
});

describe('sanitizeRtcConfig', () => {
  it('retourne la config inchangée sans iceServers', () => {
    const config = { iceTransportPolicy: 'relay' as const };
    expect(sanitizeRtcConfig(config)).toBe(config);
    expect(sanitizeRtcConfig(undefined)).toBeUndefined();
  });

  it('sanitise iceServers et conserve le reste de la config', () => {
    const config: RTCConfiguration = {
      iceTransportPolicy: 'relay',
      iceServers: [{ urls: 'turn:host?a=1?transport=tcp', credential: 'secret' }],
    };
    const result = sanitizeRtcConfig(config);
    expect(result?.iceTransportPolicy).toBe('relay');
    expect(result?.iceServers).toEqual([{ urls: 'turn:host?transport=tcp', credential: 'secret' }]);
  });
});