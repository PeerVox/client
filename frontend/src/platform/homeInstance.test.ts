import { afterEach, describe, expect, it } from 'vitest';
import { homeHost, homeHostname, homeOrigin, setHomeInstance } from './homeInstance';

afterEach(() => setHomeInstance(null));

describe('homeInstance', () => {
  it('retombe sur window.location sans instance configurée', () => {
    expect(homeOrigin()).toBe(window.location.origin);
    expect(homeHost()).toBe(window.location.host);
    expect(homeHostname()).toBe(window.location.hostname);
  });

  it("utilise l'instance configurée", () => {
    setHomeInstance('https://chat.example:8443');
    expect(homeOrigin()).toBe('https://chat.example:8443');
    expect(homeHost()).toBe('chat.example:8443');
    expect(homeHostname()).toBe('chat.example');
  });

  it('ignore une URL invalide et permet de revenir au repli', () => {
    setHomeInstance('https://a.example');
    setHomeInstance('pas une url');
    expect(homeOrigin()).toBe(window.location.origin);
  });
});
