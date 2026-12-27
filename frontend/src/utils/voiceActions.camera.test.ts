import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../audio/AudioManager', () => ({ AudioManager: { getInstance: () => ({}) } }));
vi.mock('../hooks/useWebSocket', () => ({ wsSend: vi.fn() }));
const setCameraEnabled = vi.fn(async (..._args: unknown[]) => undefined);
const room = { localParticipant: { setCameraEnabled, getTrackPublication: vi.fn() } };
vi.mock('../hooks/useLiveKit', () => ({
  getActiveRoom: () => room,
  handleScreenSharePauseAction: vi.fn(async () => {}),
}));
vi.mock('./voice', () => ({ broadcastVoiceStatus: vi.fn(), broadcastDeafenViaLiveKit: vi.fn() }));
const webkit = vi.hoisted(() => ({ gtk: false }));
vi.mock('./webkitGtk', () => ({ isWebKitGtk: () => webkit.gtk }));

import { handleCameraAction } from './voiceActions';
import { useVoiceStore } from '../stores/voiceStore';

describe('handleCameraAction', () => {
  beforeEach(() => {
    setCameraEnabled.mockClear();
    useVoiceStore.setState({ isCameraOn: false, afkPreviousAudio: null });
  });

  // Sous WebKitGTK, le simulcast n'envoie que la couche basse (320 px).
  it.each([[true, false], [false, true]])('WebKitGTK=%s : simulcast=%s', async (gtk, simulcast) => {
    webkit.gtk = gtk;
    await handleCameraAction();
    expect(setCameraEnabled).toHaveBeenCalledWith(true, expect.anything(), expect.objectContaining({ simulcast }));
  });
});
