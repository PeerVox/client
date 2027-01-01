import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { User } from '@peervox/shared';
import type { HubUpdateState } from '../../stores/projectHubStore';

// Stub AudioManager to avoid AudioWorkletNode reference error in jsdom.
// Reached transitively via authStore -> voiceStore.
vi.mock('../../audio/AudioManager', () => ({
  AudioManager: {
    getInstance: vi.fn().mockReturnValue({
      setOutputDevice: vi.fn(),
      setVolume: vi.fn(),
    }),
  },
}));

// The dot's source of truth has its own tests; here only what the You screen
// does with each state matters.
const hubState = vi.hoisted(() => ({ state: 'current' as HubUpdateState }));
vi.mock('../../hooks/useHubUpdateState', () => ({
  useHubUpdateState: () => ({ state: hubState.state, version: '1.2.0' }),
}));

import { fireEvent, render, screen, within } from '@testing-library/react';
import { useAuthStore } from '../../stores/authStore';
import { useUIStore } from '../../stores/uiStore';
import { MobileYouScreen } from './MobileYouScreen';
import { HubUpdateDot } from '../projectHub/HubUpdateDot';

const DOT = 'PeerVox was updated';

const self: User = {
  id: 'user-self',
  username: 'me',
  displayName: 'Me',
  avatar: null,
  banner: null,
  accentColor: null,
  avatarColor: null,
  bio: null,
  status: 'online',
  customStatus: null,
  isAdmin: false,
  createdAt: 0,
  homeInstance: null,
  homeUserId: null,
  replicatedInstances: [],
};

const pushMobileScreen = vi.fn();
const originalPush = useUIStore.getState().pushMobileScreen;

/** The action row whose label starts with `label` (a dot adds to the name). */
function row(label: string): HTMLElement {
  return screen.getByRole('button', { name: new RegExp(`^${label}`) });
}

beforeEach(() => {
  hubState.state = 'current';
  pushMobileScreen.mockReset();
  useUIStore.setState({ pushMobileScreen });
  useAuthStore.setState({ user: self });
});

afterEach(() => {
  useUIStore.setState({ pushMobileScreen: originalPush });
  useAuthStore.setState({ user: null });
});

describe('MobileYouScreen: PeerVox row', () => {
  it('renders a PeerVox row that pushes the backspace screen', () => {
    render(<MobileYouScreen />);

    fireEvent.click(row('PeerVox'));

    expect(pushMobileScreen).toHaveBeenCalledTimes(1);
    expect(pushMobileScreen).toHaveBeenCalledWith('peervox');
  });

  it('shows the updated dot on the PeerVox row when the instance updated since the last visit', () => {
    hubState.state = 'updated';

    render(<MobileYouScreen />);

    const dot = screen.getByRole('img', { name: DOT });
    expect(row('PeerVox')).toContainElement(dot);
    expect(screen.getAllByRole('img', { name: DOT })).toHaveLength(1);
  });

  it('draws HubUpdateDot, the same informational dot as the desktop sidebar', () => {
    hubState.state = 'updated';

    render(<MobileYouScreen />);
    const dot = screen.getByRole('img', { name: DOT });

    const { container } = render(<HubUpdateDot />);
    expect(dot.outerHTML).toBe(container.innerHTML);
  });

  it.each<HubUpdateState>(['unknown', 'first-run', 'current'])('shows no dot when the state is %s', (state) => {
    hubState.state = state;

    render(<MobileYouScreen />);

    expect(screen.queryByRole('img', { name: DOT })).toBeNull();
    expect(within(row('PeerVox')).queryByRole('img')).toBeNull();
  });

  it('puts the dot on no other row', () => {
    hubState.state = 'updated';

    render(<MobileYouScreen />);

    for (const label of ['Edit Profile', 'Friends', 'Connections', 'Voice']) {
      expect(within(row(label)).queryByRole('img', { name: DOT })).toBeNull();
    }
  });
});

describe('MobileYouScreen: the one settings list', () => {
  afterEach(() => {
    Reflect.deleteProperty(window as unknown as Record<string, unknown>, 'peervox');
    Reflect.deleteProperty(window as unknown as Record<string, unknown>, '__TAURI_INTERNALS__');
    vi.restoreAllMocks();
  });

  function asPhoneApp() {
    (window as unknown as Record<string, unknown>).peervox = {};
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    vi.spyOn(window.navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Linux; Android 14)');
  }

  it('has no second settings screen behind a gear', () => {
    render(<MobileYouScreen />);

    expect(screen.queryByRole('button', { name: 'Settings' })).toBeNull();
  });

  it('lists every panel once, grouped, each pushing its screen', () => {
    render(<MobileYouScreen />);

    expect(screen.getByRole('heading', { name: 'User Settings' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'App Settings' })).toBeInTheDocument();
    const panels: [string, string][] = [
      ['Edit Profile', 'settings-account'],
      ['Privacy', 'settings-privacy'],
      ['Connections', 'settings-connections'],
      ['Appearance', 'settings-appearance'],
      ['Voice & Video', 'settings-voice'],
      ['Notifications', 'settings-notifications'],
      ['Desktop', 'settings-desktop'],
    ];
    for (const [label, target] of panels) {
      expect(screen.getAllByRole('button', { name: new RegExp(`^${label}`) })).toHaveLength(1);
      fireEvent.click(row(label));
      expect(pushMobileScreen).toHaveBeenLastCalledWith(target);
    }
    expect(screen.queryByRole('button', { name: /^Keybinds/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /^Instance/ })).toBeNull();
  });

  it('phone app: no keybinds, the app panel is named "App"', () => {
    asPhoneApp();
    render(<MobileYouScreen />);

    expect(screen.queryByRole('button', { name: /^Keybinds/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /^Desktop/ })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'App' }));
    expect(pushMobileScreen).toHaveBeenLastCalledWith('settings-desktop');
  });

  it('desktop app in a narrow window keeps keybinds', () => {
    (window as unknown as Record<string, unknown>).peervox = {};
    render(<MobileYouScreen />);

    fireEvent.click(row('Keybinds'));
    expect(pushMobileScreen).toHaveBeenLastCalledWith('settings-keybinds');
  });

  it('admins get the instance panel under Administration', () => {
    useAuthStore.setState({ user: { ...self, isAdmin: true } });
    render(<MobileYouScreen />);

    expect(screen.getByRole('heading', { name: 'Administration' })).toBeInTheDocument();
    fireEvent.click(row('Instance'));
    expect(pushMobileScreen).toHaveBeenLastCalledWith('settings-instance');
  });
});
