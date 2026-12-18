// Smoke test des flux principaux (login -> espaces -> salons -> messages ->
// envoi -> DM) avec les VRAIS stores upstream, le bridge Tauri simulé
// (invoke) et un faux serveur Backspace derrière fetch. Le routage d'instance
// est actif : toute requête doit partir vers l'instance configurée.
import { beforeAll, describe, expect, it, vi } from 'vitest';

const INSTANCE = 'https://backspace-test.thelasky.fr';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === 'instance_url_get' ? INSTANCE : null)),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ onFocusChanged: vi.fn() }) }));
vi.mock('../hooks/useWebSocket', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../hooks/useWebSocket')>()),
  wsSend: vi.fn(),
  wsSendAll: vi.fn(),
  disconnectAllRemote: vi.fn(),
}));
vi.mock('../audio/AudioManager', () => ({
  AudioManager: { getInstance: () => ({ setOutputDevice: vi.fn(), setVolume: vi.fn(), setInputVolume: vi.fn() }) },
}));

const alice = { id: '1', username: 'alice', displayName: 'Alice', avatar: null, homeInstance: null, homeUserId: null, createdAt: 1, status: 'online' };
const bob = { id: '2', username: 'bob', displayName: 'Bob', avatar: null, homeInstance: null, homeUserId: null, createdAt: 1, status: 'online' };
const space = { id: '100', name: 'Atelier', ownerId: '1', icon: null, createdAt: 1 };
const channels = [{ id: '200', spaceId: '100', name: 'général', type: 'text', position: 0, topic: null, createdAt: 1 }];
const history = [{ id: '300', channelId: '200', userId: '2', content: 'bonjour', createdAt: 5, editedAt: null, user: bob, attachments: [], embeds: [], reactions: [] }];
const dm = { id: '500', type: 'dm', federatedId: null, members: [alice, bob], lastMessage: null, createdAt: 1 };

const calls: Array<{ method: string; url: string; auth: string | null; body: unknown }> = [];

function json(body: unknown, status = 200) {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

window.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
  const url = String(input);
  const method = init?.method ?? 'GET';
  const body = init?.body ? JSON.parse(String(init.body)) : undefined;
  calls.push({ method, url, auth: new Headers(init?.headers).get('Authorization'), body });
  const path = url.replace(`${INSTANCE}/api`, '');
  if (method === 'POST' && path === '/auth/login') return json({ token: 'jwt-alice', user: alice });
  if (method === 'GET' && path === '/spaces') return json([space]);
  if (method === 'GET' && path === '/spaces/100') return json({ ...space, channels, members: [], categories: [], roles: [] });
  if (method === 'GET' && path === '/spaces/100/channels') return json(channels);
  if (method === 'GET' && path.startsWith('/channels/200/messages')) return json(history);
  if (method === 'POST' && path === '/channels/200/messages') {
    return json({ id: '301', channelId: '200', userId: '1', content: body.content, createdAt: 6, editedAt: null, user: alice, attachments: [], embeds: [], reactions: [] }, 201);
  }
  if (method === 'GET' && path === '/dm') return json([dm]);
  if (method === 'POST' && path === '/dm') return json(dm);
  if (method === 'POST' && path === '/dm/500/messages') {
    return json({ id: '600', dmChannelId: '500', channelId: '500', userId: '1', content: body.content, createdAt: 7, editedAt: null, user: alice, attachments: [], embeds: [], reactions: [] }, 201);
  }
  return json({ error: `non simulé: ${method} ${path}` }, 404);
}) as typeof fetch;

beforeAll(async () => {
  (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  const { bootInstance } = await import('./tauriBridge');
  expect(await bootInstance()).toEqual({ tauri: true, instance: INSTANCE });
});

describe('flux principaux (stores upstream + bridge simulé)', () => {
  it('login : jeton mémorisé, utilisateur chargé, requête vers l\'instance', async () => {
    const { useAuthStore } = await import('../stores/authStore');
    await useAuthStore.getState().login('alice', 'motdepasse');
    expect(useAuthStore.getState().user?.username).toBe('alice');
    expect(useAuthStore.getState().token).toBe('jwt-alice');
    expect(calls[0]).toMatchObject({ method: 'POST', url: `${INSTANCE}/api/auth/login`, auth: null });
    expect(JSON.stringify(calls)).not.toContain('motdepasse-journalisé');
  });

  it('espaces -> salons -> messages -> envoi', async () => {
    const { useSpaceStore } = await import('../stores/spaceStore');
    const { useChatStore } = await import('../stores/chatStore');

    await useSpaceStore.getState().loadSpaces();
    expect(useSpaceStore.getState().spaces.map((s) => s.name)).toEqual(['Atelier']);

    const loaded = await useSpaceStore.getState().loadSpaceDetail('100');
    expect(loaded?.map((c) => c.name)).toEqual(['général']);

    await useChatStore.getState().loadMessages('200');
    expect(useChatStore.getState().messages.get('200')?.map((m) => m.content)).toEqual(['bonjour']);

    await useChatStore.getState().sendMessage('200', 'salut tout le monde');
    expect(useChatStore.getState().messages.get('200')?.map((m) => m.content)).toContain('salut tout le monde');
    const post = calls.find((c) => c.method === 'POST' && c.url.endsWith('/channels/200/messages'));
    expect(post).toMatchObject({ url: `${INSTANCE}/api/channels/200/messages`, auth: 'Bearer jwt-alice', body: { content: 'salut tout le monde' } });
  });

  it('DM : liste, création, envoi', async () => {
    const { api } = await import('../api/client');
    expect((await api.dm.list()).map((d) => d.id)).toEqual(['500']);
    expect((await api.dm.create({ userId: '2' } as never)).id).toBe('500');
    const sent = await api.dm.sendMessage('500', { content: 'coucou' } as never);
    expect(sent.content).toBe('coucou');
    expect(calls.every((c) => c.url.startsWith(`${INSTANCE}/api/`))).toBe(true);
  });
});
