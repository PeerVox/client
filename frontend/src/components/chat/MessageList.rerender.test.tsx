import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import type { MemberWithUser, MessageWithUser, User } from '@peervox/shared';

vi.mock('../../hooks/useWebSocket', () => ({ wsSend: vi.fn(), wsSendAll: vi.fn() }));
vi.mock('../../audio/AudioManager', () => ({
  AudioManager: { getInstance: vi.fn().mockReturnValue({ setOutputDevice: vi.fn(), setVolume: vi.fn() }) },
}));

const latestMessages = vi.fn();
vi.mock('../../utils/crossStoreResolvers', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../utils/crossStoreResolvers')>()),
  getApiForOrigin: () => ({
    channels: {
      messages: (...args: unknown[]) => latestMessages(...args),
      messagesAround: vi.fn(),
      messagesAfter: () => new Promise<never>(() => {}),
    },
  }),
}));

// Called once per render of a message row, and by nothing else.
const rowRenders = vi.fn();
vi.mock('./useAuthorMenu', () => ({
  useAuthorMenu: ({ authorId }: { authorId: string }) => {
    rowRenders(authorId);
    return () => {};
  },
}));

import { MessageList } from './MessageList';
import { useChatStore } from '../../stores/chatStore';
import { useSpaceStore } from '../../stores/spaceStore';
import { useAuthStore } from '../../stores/authStore';
import { useTransferStore } from '../../stores/transferStore';
import { ALL_PERMISSIONS, permissionsToString } from '../../utils/permissions';

const CHANNEL = 'chan-1';
const ROWS = 50;

function makeUser(id: string): User {
  return {
    id, username: id, displayName: id.toUpperCase(), avatar: null, status: 'online',
    homeInstance: null, homeUserId: null, replicatedInstances: [], createdAt: 1,
  } as unknown as User;
}
const people = Array.from({ length: 10 }, (_, i) => makeUser(`u${i}`));
const members = people.map((user) => ({ spaceId: 's1', userId: user.id, nickname: null, joinedAt: 1, user, roles: [] })) as unknown as MemberWithUser[];

function makeMessage(i: number): MessageWithUser {
  const user = people[i % people.length]!;
  return {
    id: `m${i}`, channelId: CHANNEL, userId: user.id, replyToId: null, content: `message ${i}`,
    editedAt: null, createdAt: 1_700_000_000_000 + i * 1000, user, attachments: [], embeds: [], reactions: [],
  } as unknown as MessageWithUser;
}
const rows = Array.from({ length: ROWS }, (_, i) => makeMessage(i));

beforeEach(async () => {
  Element.prototype.scrollIntoView = vi.fn();
  latestMessages.mockResolvedValue(rows);
  useAuthStore.setState({ user: people[0]!, myRowIds: new Map() });
  useSpaceStore.setState({
    spaceChannelIndex: new Map([[CHANNEL, 's1']]),
    channelToSpaceMap: new Map([[CHANNEL, 's1']]),
    channelOriginMap: new Map([[CHANNEL, '']]),
    channelPermissions: new Map([[CHANNEL, permissionsToString(ALL_PERMISSIONS)]]),
    dmChannels: [],
    members,
  });
  useChatStore.setState({ messages: new Map([[CHANNEL, rows]]), hasMore: new Map(), scrollPositions: new Map(), readStates: new Map() });
  render(<MemoryRouter><MessageList channelId={CHANNEL} /></MemoryRouter>);
  await screen.findByText('message 0');
  await act(async () => {});
  rowRenders.mockClear();
});

afterEach(() => {
  useChatStore.setState({ messages: new Map(), editingMessageId: null });
  useSpaceStore.setState({
    spaceChannelIndex: new Map(), channelToSpaceMap: new Map(), channelOriginMap: new Map(),
    channelPermissions: new Map(), members: [],
  });
  useTransferStore.setState({ transfers: new Map() });
  useAuthStore.setState({ user: null });
});

// StrictMode is off here, so each call is one row rendered.
describe('message rows re-render only for what they show', () => {
  it('renders one row for one new message', () => {
    act(() => useChatStore.setState({ messages: new Map([[CHANNEL, [...rows, makeMessage(ROWS)]]]) }));
    expect(screen.getByText(`message ${ROWS}`)).toBeTruthy();
    expect(rowRenders).toHaveBeenCalledTimes(1);
  });

  it('renders no row for the progress of a transfer', () => {
    // `updateProgress` replaces the map on every chunk.
    act(() => useTransferStore.setState({ transfers: new Map() }));
    expect(rowRenders).not.toHaveBeenCalled();
  });

  it("renders only a member's own rows when their status changes", () => {
    act(() => useSpaceStore.setState({
      members: members.map((m) => (m.userId === 'u3' ? { ...m, nickname: 'Renamed' } : m)),
    }));
    expect(screen.getAllByText('Renamed').length).toBeGreaterThan(0);
    expect(new Set(rowRenders.mock.calls.map(([id]) => id))).toEqual(new Set(['u3']));
  });

  it('renders one row when a message enters edit mode', () => {
    act(() => useChatStore.setState({ editingMessageId: 'm0' }));
    // The row itself, and once more for the effect that fills its edit field.
    expect(rowRenders.mock.calls.length).toBeLessThanOrEqual(2);
  });
});
