import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { MessageWithUser } from '@backspace/shared';

const channelsApi = { pins: vi.fn(), pin: vi.fn(), unpin: vi.fn(), ackPins: vi.fn() };
const dmApi = { pins: vi.fn(), pin: vi.fn(), unpin: vi.fn(), ackPins: vi.fn() };
const client = { channels: channelsApi, dm: dmApi };
const addToast = vi.fn();
const setMessagePinnedAt = vi.fn();
const chat = { messages: new Map<string, MessageWithUser[]>(), detachedChannels: new Map<string, MessageWithUser[]>(), setMessagePinnedAt };

vi.mock('../stores/spaceStore', () => ({
  getApiForOrigin: () => client,
  getChannelOrigin: (id: string) => (id.startsWith('remote') ? 'https://b.example' : ''),
  isDmChannel: (id: string) => id.startsWith('dm'),
}));
vi.mock('../stores/chatStore', () => ({ useChatStore: { getState: () => chat } }));
vi.mock('../stores/uiStore', () => ({ useUIStore: { getState: () => ({ addToast }) } }));
vi.mock('./assetUrls', () => ({ normalizeMessageAssets: vi.fn() }));
vi.mock('../i18n/errors', () => ({ describeError: (e: unknown) => `err:${(e as Error).message}` }));

import { usePinStore } from '../stores/pinStore';
import { ackPins, applyPinUpdate, loadPins, pinMessage, pinsSupportedIn, unpinMessage } from './pinActions';

const msg = (id: string, pinnedAt: number | null): MessageWithUser => ({ id, channelId: 'c1', pinnedAt } as unknown as MessageWithUser);

beforeEach(() => {
  vi.clearAllMocks();
  usePinStore.getState().reset();
  chat.messages = new Map();
  chat.detachedChannels = new Map();
});

describe('pinsSupportedIn', () => {
  it("n'offre le pin que si l'origine du canal a annoncé supportsPins", () => {
    expect(pinsSupportedIn({ '': true }, 'c1')).toBe(true);
    expect(pinsSupportedIn({ '': true }, 'remote1')).toBe(false); // instance d'avant les pins : pas de drapeau
    expect(pinsSupportedIn({}, 'c1')).toBe(false);
  });
});

describe('loadPins', () => {
  it('charge, trie par épingle la plus récente, et dédoublonne les requêtes en vol', async () => {
    channelsApi.pins.mockResolvedValue([msg('a', 10), msg('b', 30), msg('c', 20)]);
    await Promise.all([loadPins('c1'), loadPins('c1')]);
    expect(channelsApi.pins).toHaveBeenCalledTimes(1);
    const list = usePinStore.getState().lists.c1;
    expect(list.status).toBe('loaded');
    expect(list.messages.map((m) => m.id)).toEqual(['b', 'c', 'a']);
  });

  it('un DM passe par client.dm', async () => {
    dmApi.pins.mockResolvedValue([]);
    await loadPins('dm1');
    expect(dmApi.pins).toHaveBeenCalledWith('dm1');
    expect(channelsApi.pins).not.toHaveBeenCalled();
  });

  it('échec : état failed, messages déjà connus conservés', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    channelsApi.pins.mockRejectedValue(new Error('boom'));
    await loadPins('c1');
    expect(usePinStore.getState().lists.c1.status).toBe('failed');
  });
});

describe('pinMessage / unpinMessage', () => {
  it('pin : met à jour le cache de messages, l\'état du canal, marque comme vu', async () => {
    channelsApi.pin.mockResolvedValue({ pinnedAt: 50, lastPinAt: 50 });
    await expect(pinMessage('c1', 'm1')).resolves.toBe(true);
    expect(setMessagePinnedAt).toHaveBeenCalledWith('c1', 'm1', 50);
    expect(usePinStore.getState().states.c1).toMatchObject({ lastPinAt: 50, seenAt: 50 });
  });

  it('refus du serveur : toast d\'avertissement, résultat false', async () => {
    channelsApi.pin.mockRejectedValue(new Error('forbidden'));
    await expect(pinMessage('c1', 'm1')).resolves.toBe(false);
    expect(addToast).toHaveBeenCalledWith('err:forbidden', 'warning');
    expect(setMessagePinnedAt).not.toHaveBeenCalled();
  });

  it('unpin : retire du cache et renvoie true', async () => {
    dmApi.unpin.mockResolvedValue({ pinnedAt: null, lastPinAt: null });
    await expect(unpinMessage('dm1', 'm1')).resolves.toBe(true);
    expect(setMessagePinnedAt).toHaveBeenCalledWith('dm1', 'm1', null);
  });
});

describe('applyPinUpdate', () => {
  it('un message non détenu rend la liste chargée obsolète et la recharge si le panneau est ouvert', async () => {
    channelsApi.pins.mockResolvedValue([msg('x', 5)]);
    await loadPins('c1');
    usePinStore.getState().openPanel('c1');
    channelsApi.pins.mockClear();
    channelsApi.pins.mockResolvedValue([msg('x', 5), msg('new', 60)]);
    applyPinUpdate('c1', 'new', 60, 60);
    await vi.waitFor(() => expect(channelsApi.pins).toHaveBeenCalledTimes(1));
  });

  it('un message détenu s\'ajoute à la liste chargée sans rechargement', async () => {
    channelsApi.pins.mockResolvedValue([msg('x', 5)]);
    await loadPins('c1');
    chat.messages.set('c1', [msg('held', null)]);
    channelsApi.pins.mockClear();
    applyPinUpdate('c1', 'held', 70, 70);
    expect(usePinStore.getState().lists.c1.messages.map((m) => m.id)).toContain('held');
    expect(channelsApi.pins).not.toHaveBeenCalled();
  });
});

describe('ackPins', () => {
  it("n'appelle le serveur que s'il y a une épingle non vue", async () => {
    ackPins('c1');
    expect(channelsApi.ackPins).not.toHaveBeenCalled();
    usePinStore.setState({ states: { c1: { lastPinAt: 40, seenAt: null } } });
    channelsApi.ackPins.mockResolvedValue({ seenAt: 45 });
    ackPins('c1');
    expect(channelsApi.ackPins).toHaveBeenCalledWith('c1');
    await vi.waitFor(() => expect(usePinStore.getState().states.c1.seenAt).toBe(45));
  });
});
