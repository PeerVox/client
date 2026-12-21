import { describe, it, expect } from 'vitest';
import { sanitizeTurnUrl } from './iceSanitize';

// RC28 — formes limites d'URL TURN (query vide, fragment, `??`, `?` final, casse du schéma).
describe('RC28 sanitizeTurnUrl — formes limites', () => {
  it.each([
    ['turn:host:3478?', 'turn:host:3478'],
    ['turn:host:3478?transport=udp&', 'turn:host:3478?transport=udp'],
    ['turn:host:3478?transport=udp#f', 'turn:host:3478?transport=udp'],
    ['TURN:host:3478?a?transport=udp', 'TURN:host:3478?transport=udp'],
    ['turn:host:3478??transport=udp', 'turn:host:3478?transport=udp'],
    ['turn:host:3478?transport=udp?', 'turn:host:3478?transport=udp'],
    ['turns:host:443?transport=tcp', 'turns:host:443?transport=tcp'],
  ])('%s => %s', (input, expected) => {
    expect(sanitizeTurnUrl(input)).toBe(expected);
  });
});
