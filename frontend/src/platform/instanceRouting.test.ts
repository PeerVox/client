import { describe, expect, it } from 'vitest';
import { resolveInstanceUrl } from './instanceRouting';

const I = 'https://chat.example';
const P = 'tauri://localhost';

describe('resolveInstanceUrl', () => {
  it('réécrit les chemins relatifs api/uploads', () => {
    expect(resolveInstanceUrl('/api/auth/login', I, P)).toBe('https://chat.example/api/auth/login');
    expect(resolveInstanceUrl('/uploads/a.png', I, P)).toBe('https://chat.example/uploads/a.png');
  });
  it('passe /ws en wss', () => {
    expect(resolveInstanceUrl('wss://localhost/ws', I, 'https://localhost')).toBe('wss://chat.example/ws');
    expect(resolveInstanceUrl('/ws', 'http://h:3005', P)).toBe('ws://h:3005/ws');
  });
  it('ne touche pas aux autres URLs', () => {
    expect(resolveInstanceUrl('/icons/a.png', I, P)).toBe('/icons/a.png');
    expect(resolveInstanceUrl('https://other.example/api/x', I, P)).toBe('https://other.example/api/x');
    expect(resolveInstanceUrl('//cdn.example/api/x', I, P)).toBe('//cdn.example/api/x');
    expect(resolveInstanceUrl('data:image/png;base64,AA', I, P)).toBe('data:image/png;base64,AA');
    expect(resolveInstanceUrl('/apiary', I, P)).toBe('/apiary');
  });
  it('réécrit une URL absolue vers la page (même hôte)', () => {
    expect(resolveInstanceUrl('http://localhost:1420/api/x?y=1', I, 'http://localhost:1420')).toBe('https://chat.example/api/x?y=1');
  });
});
