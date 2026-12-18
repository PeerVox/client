import { afterEach, describe, expect, it } from 'vitest';
import { setHomeInstance } from './homeInstance';
import { tusEndpoint, resolveTusUrl } from '../utils/tusUrl';
import { spaceInviteUrl } from '../utils/inviteParser';

afterEach(() => setHomeInstance(null));

describe("consommateurs d'origine avec une instance configurée (Tauri)", () => {
  it("tus : l'endpoint d'accueil est celui de l'instance, pas de la page", () => {
    setHomeInstance('https://chat.example');
    expect(tusEndpoint('')).toBe('https://chat.example/api/files/');
    expect(resolveTusUrl('/api/files/abc', undefined)).toBe('https://chat.example/api/files/abc');
    expect(tusEndpoint('https://autre.example')).toBe('https://autre.example/api/files/');
  });

  it("invitations : le lien généré pointe l'instance configurée", () => {
    setHomeInstance('https://chat.example');
    expect(spaceInviteUrl('', 'CODE')).toContain('https://chat.example');
  });

  it('sans instance, comportement upstream (origine de la page)', () => {
    expect(tusEndpoint('')).toBe(`${window.location.origin}/api/files/`);
  });
});
