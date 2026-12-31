import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MessageWithUser, User } from '@peervox/shared';
import { useAuthStore } from '../../stores/authStore';
import { useSpaceStore } from '../../stores/spaceStore';
import { useChatStore } from '../../stores/chatStore';
import { useUIStore } from '../../stores/uiStore';
import { PermissionBits } from '../../utils/permissions';
import { Message } from './Message';

vi.mock('../../hooks/useWebSocket', () => ({ wsSend: vi.fn().mockReturnValue(true) }));

const HOST = 'https://host.test';
const user = (id: string, username: string): User => ({
  id, username, displayName: null, avatar: null, banner: null, accentColor: null, avatarColor: null,
  bio: null, status: 'online', customStatus: null, isAdmin: false, createdAt: 1,
  homeInstance: null, homeUserId: null, replicatedInstances: [],
}) as unknown as User;
const bob = user('bob-host', 'bob');
const message = {
  id: 'msg-1', channelId: 'ch-1', dmChannelId: '', userId: bob.id, content: 'hello', createdAt: 1000,
  user: bob, attachments: [], embeds: [], reactions: [],
} as unknown as MessageWithUser;

function swipeRow(distance: number) {
  render(<Message message={message} isCompact={false} isFirstInGroup previousMessageId={null} />, { wrapper: MemoryRouter });
  const row = screen.getByRole('article');
  const at = (x: number) => ({ touches: [{ clientX: x, clientY: 200 }] });
  fireEvent.touchStart(row, at(100));
  fireEvent.touchMove(row, at(115));
  fireEvent.touchMove(row, at(100 + distance));
  fireEvent.touchEnd(row);
}

function grant(bits: bigint) {
  useSpaceStore.setState({
    currentSpaceId: 'space-1',
    channelToSpaceMap: new Map([['ch-1', 'space-1']]),
    channelOriginMap: new Map([['ch-1', HOST]]),
    channelPermissions: new Map([['ch-1', bits]]),
  });
}

beforeEach(() => {
  useAuthStore.setState({ user: user('me', 'alice') });
  useChatStore.setState({ replyTargets: new Map() });
  useUIStore.setState({ isMobile: true });
});

afterEach(() => {
  cleanup();
  useUIStore.setState({ isMobile: false });
  useSpaceStore.setState({
    currentSpaceId: null, channelToSpaceMap: new Map(), channelOriginMap: new Map(), channelPermissions: new Map(),
  });
  useAuthStore.setState({ user: null });
});

describe('Message swipe to reply (mobile)', () => {
  it('swiping a message to the right starts a reply to it', () => {
    grant(PermissionBits.SEND_MESSAGES);
    swipeRow(90);
    expect(useChatStore.getState().replyTargets.get('ch-1')?.id).toBe('msg-1');
  });

  it('does nothing without the right to send in the channel', () => {
    grant(0n);
    swipeRow(90);
    expect(useChatStore.getState().replyTargets.get('ch-1')).toBeUndefined();
  });

  it('does nothing on desktop', () => {
    useUIStore.setState({ isMobile: false });
    grant(PermissionBits.SEND_MESSAGES);
    swipeRow(90);
    expect(useChatStore.getState().replyTargets.get('ch-1')).toBeUndefined();
  });
});
