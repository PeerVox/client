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

  // Besoins identifiés par l'audit, non satisfaits par la CSP actuelle (propositions à Codex).
  it.todo("frame-src https: — embeds iframe (VideoEmbed, RichEmbed) bloqués par default-src 'self'");
  it.todo("connect-src blob: data: — fetch() d'URL blob:/data: (imageActions, imageMenuItems)");
});
