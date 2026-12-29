import { describe, expect, it } from 'vitest';
import { installInstanceRouting, resolveCssUrls, resolveInstanceUrl } from './instanceRouting';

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

describe('installInstanceRouting : propriété src des médias', () => {
  it('réécrit img.src, audio.src et setAttribute vers l\'instance', () => {
    installInstanceRouting('https://chat.example');
    const img = new Image();
    img.src = '/api/uploads/a.png';
    expect(img.getAttribute('src')).toBe('https://chat.example/api/uploads/a.png');
    const audio = document.createElement('audio');
    audio.src = '/uploads/x.ogg';
    expect(audio.getAttribute('src')).toBe('https://chat.example/uploads/x.ogg');
    const video = document.createElement('video');
    video.setAttribute('src', '/api/uploads/v.mp4');
    expect(video.getAttribute('src')).toBe('https://chat.example/api/uploads/v.mp4');
    const sound = new Image();
    sound.src = '/sounds/join.ogg';
    expect(sound.getAttribute('src')).toBe('/sounds/join.ogg');
  });
});

describe('installInstanceRouting : images de fond (bannières)', () => {
  it('réécrit les url() d\'instance, garde les autres', () => {
    expect(resolveCssUrls('url(/api/uploads/b.png)', I, P)).toBe('url(https://chat.example/api/uploads/b.png)');
    expect(resolveCssUrls('url("/uploads/b.png")', I, P)).toBe('url("https://chat.example/uploads/b.png")');
    expect(resolveCssUrls('linear-gradient(red, blue)', I, P)).toBe('linear-gradient(red, blue)');
    expect(resolveCssUrls('url(https://other.example/b.png)', I, P)).toBe('url(https://other.example/b.png)');
  });
  it('réécrit style.backgroundImage et setProperty', () => {
    installInstanceRouting('https://chat.example');
    const div = document.createElement('div');
    div.style.backgroundImage = 'url(/api/uploads/banner.png)';
    expect(div.style.backgroundImage).toContain('https://chat.example/api/uploads/banner.png');
    const other = document.createElement('div');
    other.style.setProperty('background-image', 'url(/uploads/x.png)');
    expect(other.style.getPropertyValue('background-image')).toContain('https://chat.example/uploads/x.png');
  });
});
