import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
import { InstancePicker } from './InstancePicker';

describe('InstancePicker', () => {
  it("enregistre l'instance saisie via instance_url_set", async () => {
    invoke.mockResolvedValue(undefined);
    Object.defineProperty(window, 'location', { value: { ...window.location, reload: vi.fn() }, writable: true });
    render(<InstancePicker />);
    const input = screen.getByRole('textbox');
    await userEvent.clear(input);
    await userEvent.type(input, 'https://chat.example');
    await userEvent.click(screen.getByRole('button'));
    expect(invoke).toHaveBeenCalledWith('instance_url_set', { url: 'https://chat.example' });
  });

  it("affiche une erreur si l'adresse est refusée", async () => {
    invoke.mockRejectedValue('invalide');
    render(<InstancePicker />);
    await userEvent.click(screen.getByRole('button'));
    expect(await screen.findByRole('alert')).toBeTruthy();
  });
});
