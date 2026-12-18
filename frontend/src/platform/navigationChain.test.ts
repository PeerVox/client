// Chaîne de navigation espaces -> salons -> messages avec le shell Tauri simulé.
// Le vrai WebView n'est pas disponible sur l'hôte de CI/dev : `invoke()` et
// `fetch` sont remplacés par un faux backend à état.
import { beforeEach, describe, expect, it, vi } from 'vitest';

const INSTANCE = 'https://backspace-test.thelasky.fr';
const SPACES = [{ id: '100', name: 'Atelier', ownerId: '1', createdAt: 1 }];
const CHANNELS = [
  { id: '200', spaceId: '100', name: 'général', type: 'text', position: 0 },
  { id: '201', spaceId: '100', name: 'vocal', type: 'voice', position: 1 },
];
const messages: Array<{ id: string; channelId: string; content: string }> = [
  { id: '300', channelId: '200', content: 'bonjour' },
];

const invoke = vi.fn(async (cmd: string, args: Record<string, string> = {}) => {
  switch (cmd) {
    case 'instance_url_get': return INSTANCE;
    case 'spaces_list': return SPACES;
    case 'channels_list': return CHANNELS.filter((c) => c.spaceId === args.spaceId);
    case 'messages_list': return messages.filter((m) => m.channelId === args.channelId);
    case 'messages_send': {
      const m = { id: String(300 + messages.length), channelId: args.channelId!, content: args.content! };
      messages.push(m);
      return m;
    }
    default: throw new Error(`commande inconnue: ${cmd}`);
  }
});
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: [string, Record<string, string>?]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));

// Faux réseau posé AVANT l'installation du routage (qui enveloppe window.fetch,
// une seule fois par fichier de test).
const calls: Array<{ url: string; auth: string | null }> = [];
window.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
  const url = String(input);
  calls.push({ url, auth: new Headers(init?.headers).get('Authorization') });
  const body = url.endsWith('/spaces') ? SPACES
    : url.endsWith('/spaces/100/channels') ? CHANNELS
    : url.includes('/channels/200/messages') ? [messages[0]]
    : null;
  return new Response(JSON.stringify(body), { status: body ? 200 : 404, headers: { 'Content-Type': 'application/json' } });
}) as typeof fetch;

beforeEach(() => {
  invoke.mockClear();
  messages.splice(1);
  (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
});

describe('navigation via IPC (nativeApi)', () => {
  it('espaces -> salons -> messages -> envoi', async () => {
    const { nativeApi, bootInstance } = await import('./tauriBridge');
    const boot = await bootInstance();
    expect(boot).toEqual({ tauri: true, instance: INSTANCE });

    const spaces = await nativeApi.spacesList(INSTANCE);
    expect(spaces.map((s) => s.name)).toEqual(['Atelier']);

    const channels = await nativeApi.channelsList(INSTANCE, spaces[0]!.id);
    const text = channels.find((c) => c.type === 'text')!;
    expect(text.name).toBe('général');

    const history = await nativeApi.messagesList(INSTANCE, text.id);
    expect(history.map((m) => m.content)).toEqual(['bonjour']);

    const sent = await nativeApi.messagesSend(INSTANCE, text.id, 'salut');
    expect(sent.channelId).toBe(text.id);
    expect((await nativeApi.messagesList(INSTANCE, text.id)).map((m) => m.content)).toEqual(['bonjour', 'salut']);
  });

  it("un salon d'un autre espace n'est pas listé", async () => {
    const { nativeApi } = await import('./tauriBridge');
    expect(await nativeApi.channelsList(INSTANCE, '999')).toEqual([]);
  });

  it("propage l'erreur d'une commande refusée", async () => {
    invoke.mockRejectedValueOnce('Identifiant de canal invalide');
    const { nativeApi } = await import('./tauriBridge');
    await expect(nativeApi.messagesList(INSTANCE, 'x')).rejects.toBe('Identifiant de canal invalide');
  });
});

describe("navigation REST de l'UI upstream (api/client.ts) via le routage d'instance", () => {
  it("les appels relatifs /api partent vers l'instance configurée avec le jeton de l'UI", async () => {
    calls.length = 0;
    localStorage.setItem('backspace_token', 'jeton-ui');

    const { bootInstance } = await import('./tauriBridge');
    await bootInstance();
    const { api } = await import('../api/client');

    const spaces = await api.spaces.list();
    const channels = await api.channels.list(spaces[0]!.id);
    const msgs = await api.channels.messages(channels[0]!.id);

    expect(msgs).toHaveLength(1);
    expect(calls.map((c) => c.url)).toEqual([
      `${INSTANCE}/api/spaces`,
      `${INSTANCE}/api/spaces/100/channels`,
      expect.stringMatching(`^${INSTANCE}/api/channels/200/messages\\?`),
    ]);
    expect(calls.every((c) => c.auth === 'Bearer jeton-ui')).toBe(true);
  });
});
