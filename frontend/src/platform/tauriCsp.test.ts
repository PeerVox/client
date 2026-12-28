// Lit la CSP de src-tauri/tauri.conf.json (lecture seule) et vérifie ce dont
// dépendent les chemins média du frontend. Voir analysis/M1-MEDIA-AUDIT.md.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const conf = JSON.parse(readFileSync(resolve(import.meta.dirname, '../../../src-tauri/tauri.conf.json'), 'utf8'));
const csp: Record<string, string[]> = Object.fromEntries(
  String(conf.app.security.csp)
    .split(';')
    .map((d: string) => d.trim().split(/\s+/))
    .filter((p: string[]) => p[0])
    .map(([name, ...values]: string[]) => [name, values]),
);

describe('CSP Tauri vs chemins média', () => {
  it('media-src : blob: (enregistrements / aperçus), https: (uploads), data:', () => {
    expect(csp['media-src']).toEqual(expect.arrayContaining(["'self'", 'blob:', 'https:', 'data:']));
  });
  it("worker-src blob: (worker de heartbeat WebSocket créé via URL.createObjectURL)", () => {
    expect(csp['worker-src']).toContain('blob:');
  });
  it("script-src 'wasm-unsafe-eval' (rnnoise.wasm du suppresseur de bruit) et 'self' (worklet)", () => {
    expect(csp['script-src']).toEqual(expect.arrayContaining(["'self'", "'wasm-unsafe-eval'"]));
  });
  it('connect-src wss: (signalisation LiveKit, WebSocket instance) et https:', () => {
    expect(csp['connect-src']).toEqual(expect.arrayContaining(['wss:', 'https:']));
  });
  it('img-src blob: et data: (aperçus, vignettes)', () => {
    expect(csp['img-src']).toEqual(expect.arrayContaining(['blob:', 'data:']));
  });

  // Besoins déjà satisfaits par la CSP actuelle (correctifs CSP, analysis/CSP-FIXES.md).
  it('frame-src https: — embeds iframe (VideoEmbed, RichEmbed) autorisés', () => {
    expect(csp['frame-src']).toContain('https:');
  });
  it('connect-src blob: data: — fetch() d\'URL blob:/data: (imageActions, imageMenuItems)', () => {
    expect(csp['connect-src']).toEqual(expect.arrayContaining(['blob:', 'data:']));
  });

  it.each(['linux', 'macos'])('%s : la même CSP, plus la seule adresse locale du moteur vocal', (os) => {
    const own = JSON.parse(readFileSync(resolve(import.meta.dirname, `../../../src-tauri/tauri.${os}.conf.json`), 'utf8'));
    expect(own.app.security.csp.replace(' ws://127.0.0.1:*', '')).toBe(conf.app.security.csp);
    expect(own.app.security.csp).toContain('connect-src');
    expect(conf.app.security.csp).not.toContain('ws://');
  });

  // En attente de preuve (analysis/V1-VOICE-BUG.md §2-H1) : élargir la CSP est une décision sécurité humaine.
  it.todo("connect-src ws: (+ http:) — signalisation LiveKit en ws:// (le serveur upstream l'autorise : utils/csp.ts) ; sans cela room.connect échoue et le vocal se ferme aussitôt (analysis/V1-VOICE-BUG.md)");
});
