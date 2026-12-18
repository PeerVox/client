import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, act } from '@testing-library/react';
import { ScreenShareSetup } from './ScreenShareSetup';
import { useScreenShareSetupStore } from '../../stores/screenShareSetupStore';
import i18n from '../../i18n';

vi.mock('../../audio/AudioManager', () => ({
  AudioManager: { getInstance: () => ({}) },
}));

// Sous Tauri, window.backspace existe (bridge) mais sans liste de sources :
// le sélecteur doit se comporter comme dans un navigateur (getDisplayMedia natif).
describe('ScreenShareSetup sous Tauri', () => {
  beforeEach(() => {
    (window as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    (window as unknown as { backspace: unknown }).backspace = {
      platform: 'win32',
      onScreenShareSources: vi.fn(),
      selectScreenSource: vi.fn(),
    };
    Object.defineProperty(navigator, 'mediaDevices', {
      configurable: true,
      value: { getDisplayMedia: vi.fn() },
    });
  });

  it("affiche l'invite « Choisir » du navigateur, pas la grille de sources Electron", async () => {
    render(<ScreenShareSetup />);
    await act(async () => { useScreenShareSetupStore.getState().open(); });
    const hint = i18n.t('voice:screenPicker.chooseHint');
    expect(await screen.findByText(hint)).toBeTruthy();
    expect(window.backspace!.selectScreenSource).not.toHaveBeenCalled();
  });
});
