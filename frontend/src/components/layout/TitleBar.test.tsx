import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, act, waitFor } from '@testing-library/react';
import i18n from '../../i18n';

const wc = vi.hoisted(() => ({
  minimize: vi.fn(),
  toggleMaximize: vi.fn(),
  close: vi.fn(),
  isMaximized: vi.fn(),
  toggleFullscreen: vi.fn(),
  onMaximizedChange: vi.fn(),
}));
vi.mock('../../platform/windowControls', () => ({ windowControls: wc }));

import { TitleBar } from './TitleBar';

let emitMaximized: (m: boolean) => void = () => {};
const label = (k: string) => i18n.t(`desktop:window.${k}`);

beforeEach(() => {
  Object.values(wc).forEach((f) => f.mockReset());
  wc.minimize.mockResolvedValue(undefined);
  wc.toggleMaximize.mockResolvedValue(undefined);
  wc.close.mockResolvedValue(undefined);
  wc.toggleFullscreen.mockResolvedValue(undefined);
  wc.isMaximized.mockResolvedValue(false);
  wc.onMaximizedChange.mockImplementation(async (cb: (m: boolean) => void) => {
    emitMaximized = cb;
    return () => {};
  });
});

describe('TitleBar', () => {
  it('rend réduire, maximiser et fermer avec des libellés accessibles', async () => {
    render(<TitleBar />);
    expect(await screen.findByRole('button', { name: label('minimize') })).toBeTruthy();
    expect(screen.getByRole('button', { name: label('maximize') })).toBeTruthy();
    expect(screen.getByRole('button', { name: label('close') })).toBeTruthy();
    expect(screen.getByRole('group', { name: label('controls') })).toBeTruthy();
  });

  it('expose une zone de déplacement Tauri', () => {
    const { container } = render(<TitleBar />);
    expect(container.querySelector('[data-tauri-drag-region]')).not.toBeNull();
  });

  it('branche réduire et fermer sur les commandes natives', async () => {
    render(<TitleBar />);
    fireEvent.click(screen.getByRole('button', { name: label('minimize') }));
    fireEvent.click(screen.getByRole('button', { name: label('close') }));
    expect(wc.minimize).toHaveBeenCalledTimes(1);
    expect(wc.close).toHaveBeenCalledTimes(1);
  });

  it("maximise puis affiche « Restaurer » d'après l'état réel", async () => {
    wc.isMaximized.mockResolvedValueOnce(false).mockResolvedValue(true);
    render(<TitleBar />);
    fireEvent.click(await screen.findByRole('button', { name: label('maximize') }));
    expect(wc.toggleMaximize).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole('button', { name: label('restore') })).toBeTruthy();
  });

  it("bascule localement si la commande d'état n'existe pas encore", async () => {
    wc.isMaximized.mockRejectedValue(new Error('unknown command'));
    render(<TitleBar />);
    fireEvent.click(screen.getByRole('button', { name: label('maximize') }));
    expect(await screen.findByRole('button', { name: label('restore') })).toBeTruthy();
  });

  it("suit l'événement de changement d'état de la fenêtre", async () => {
    render(<TitleBar />);
    await waitFor(() => expect(wc.onMaximizedChange).toHaveBeenCalled());
    await act(async () => { emitMaximized(true); });
    expect(screen.getByRole('button', { name: label('restore') })).toBeTruthy();
  });

  it('double-clic sur la barre : maximise ; sur un bouton : rien', async () => {
    const { container } = render(<TitleBar />);
    fireEvent.doubleClick(screen.getByRole('button', { name: label('minimize') }));
    expect(wc.toggleMaximize).not.toHaveBeenCalled();
    fireEvent.doubleClick(container.querySelector('[data-tauri-drag-region]')!);
    await waitFor(() => expect(wc.toggleMaximize).toHaveBeenCalledTimes(1));
  });

  it('F11 demande le plein écran, et un échec de commande est sans effet', async () => {
    wc.toggleFullscreen.mockRejectedValue(new Error('unknown command'));
    render(<TitleBar />);
    fireEvent.keyDown(window, { key: 'F11' });
    expect(wc.toggleFullscreen).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(window, { key: 'a' });
    expect(wc.toggleFullscreen).toHaveBeenCalledTimes(1);
  });
});
