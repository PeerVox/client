// Causes serveur de l'échec d'entrée vocale (routes/livekit.ts) : chaque code doit avoir
// un texte dans les 5 locales, de même que le titre du toast (voice:status.connectionFailed).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { HttpError } from '../api/client';
import { setLanguage } from '.';
import { describeError } from './errors';

const LANGS = ['en', 'de', 'pt', 'ru', 'zh'] as const;
const CODES = ['voice_disabled', 'voice_connect_forbidden', 'channel_not_found', 'invalid_credentials', 'not_dm_member', 'validation_failed', 'unauthorized', 'account_deleted'] as const;
const read = (l: string, ns: string) =>
  JSON.parse(readFileSync(resolve(import.meta.dirname, `../locales/${l}/${ns}.json`), 'utf8'));

afterEach(async () => { await setLanguage('en'); });

describe('échec vocal : textes dans les 5 locales', () => {
  it.each(LANGS)('%s : codes serveur et titre du toast présents et non vides', (l) => {
    const errors = read(l, 'errors');
    for (const code of CODES) expect(String(errors[code] ?? '').trim(), `${l}:${code}`).not.toBe('');
    expect(String(read(l, 'voice').status?.connectionFailed ?? '').trim()).not.toBe('');
  });

  it.each(LANGS)('%s : describeError traduit chaque code (pas le message brut du serveur)', async (l) => {
    await setLanguage(l);
    for (const code of CODES) {
      const text = describeError(new HttpError(500, 'RAW-SERVER-MESSAGE', undefined, code as never));
      expect(text, `${l}:${code}`).toBe(read(l, 'errors')[code]);
      expect(text).not.toContain('RAW-SERVER-MESSAGE');
    }
  });
});
