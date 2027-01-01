import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { User } from '@peervox/shared';
import type { VoiceLevel } from '../../audio/AudioManager';

const audio = vi.hoisted(() => {
  const listeners = new Set<(level: VoiceLevel) => void>();
  return {
    listeners,
    current: null as VoiceLevel | null,
    publish(level: VoiceLevel) {
      this.current = level;
      for (const cb of listeners) cb(level);
    },
  };
});

vi.mock('../../audio/AudioManager', () => ({
  AudioManager: {
    getInstance: () => ({
      setOutputDevice: vi.fn(),
      setVolume: vi.fn(),
      resumeContext: vi.fn(() => Promise.resolve()),
      getVoiceLevel: () => audio.current,
      onVoiceLevel: (cb: (level: VoiceLevel) => void) => {
        audio.listeners.add(cb);
        return () => audio.listeners.delete(cb);
      },
    }),
  },
}));
vi.mock('../../hooks/useHubUpdateState', () => ({
  useHubUpdateState: () => ({ state: 'current', version: '1.2.0' }),
}));

import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { useAuthStore } from '../../stores/authStore';
import { useSpaceStore } from '../../stores/spaceStore';
import { useUIStore } from '../../stores/uiStore';
import { useVoiceStore } from '../../stores/voiceStore';
import { ChannelSidebar } from './ChannelSidebar';

const jasper: User = {
  id: 'jasper', username: 'jasper', displayName: 'Jasper', avatar: null, banner: null,
  accentColor: null, avatarColor: null, bio: null, status: 'online', customStatus: null,
  isAdmin: false, createdAt: 1, homeInstance: null, homeUserId: null, replicatedInstances: [],
};

function litBars(): Element[] {
  return [...screen.getByTestId('mic-level-bars').children].filter((bar) => !bar.className.includes('bg-interactive-muted'));
}

beforeEach(() => {
  audio.current = null;
  audio.listeners.clear();
  useSpaceStore.setState({ spaces: [], currentSpaceId: null, channels: [], dmChannels: [] });
  useUIStore.setState({ showDms: true, isMobile: false });
  useAuthStore.setState({ user: jasper, trueHomeStatus: null });
  useVoiceStore.setState({ inputVolume: 32 });
});

afterEach(() => useAuthStore.setState({ user: null, trueHomeStatus: null }));

describe('ChannelSidebar mic level bars', () => {
  it('follow the reported voice level, unscaled by the input volume, and turn green when active', async () => {
    render(<MemoryRouter initialEntries={['/channels/@me']}><ChannelSidebar /></MemoryRouter>);
    await userEvent.click(screen.getByTitle('Input Devices'));
    expect(litBars()).toHaveLength(0);

    // -50 dBFS sits halfway on the -100..0 scale: 10 of 20 bars.
    act(() => audio.publish({ levelDb: -50, active: true }));
    expect(litBars()).toHaveLength(10);
    expect(litBars().every((bar) => bar.className.includes('bg-status-online'))).toBe(true);

    act(() => audio.publish({ levelDb: -80, active: false }));
    expect(litBars()).toHaveLength(4);
    expect(litBars().some((bar) => bar.className.includes('bg-status-online'))).toBe(false);
  });
});
