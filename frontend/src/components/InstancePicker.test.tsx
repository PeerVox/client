import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { setLanguage } from '../i18n';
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

  it("avertit pour http:// sans bloquer l'envoi", async () => {
    invoke.mockReset();
    invoke.mockResolvedValue(undefined);
    render(<InstancePicker />);
    const input = screen.getByRole('textbox');
    await userEvent.clear(input);
    await userEvent.type(input, 'http://192.168.1.10:3005');
    expect(screen.getByRole('status')).toBeTruthy();
    await userEvent.click(screen.getByRole('button'));
    expect(invoke).toHaveBeenCalledWith('instance_url_set', { url: 'http://192.168.1.10:3005' });
  });

  it("pas d'avertissement pour https://", async () => {
    render(<InstancePicker />);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('champ URL : pas de majuscule/correction automatique, zones sûres appliquées', () => {
    const { container } = render(<InstancePicker />);
    const input = screen.getByRole('textbox');
    expect(input.getAttribute('autocapitalize')).toBe('none');
    expect(input.getAttribute('autocorrect')).toBe('off');
    const root = container.firstElementChild as HTMLElement;
    expect(root.style.paddingTop).toContain('var(--safe-top)');
    expect(root.style.paddingBottom).toContain('var(--safe-bottom)');
  });

  it('mobile : pas de focus automatique (le clavier masquerait le formulaire)', () => {
    const ua = vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Linux; Android 14)');
    render(<InstancePicker />);
    expect(document.activeElement).not.toBe(screen.getByRole('textbox'));
    ua.mockRestore();
  });

  it.each(['en', 'de', 'pt', 'ru', 'zh'] as const)('texte localisé (%s)', async (lang) => {
    const msgs = JSON.parse(readFileSync(resolve(import.meta.dirname, `../locales/${lang}/desktop.json`), 'utf8')).instancePicker;
    for (const k of ['title', 'hint', 'continue', 'invalid', 'insecure']) expect(String(msgs[k]).trim()).not.toBe('');
    await setLanguage(lang);
    invoke.mockReset();
    invoke.mockRejectedValue('invalide');
    render(<InstancePicker />);
    expect(screen.getByRole('heading').textContent).toBe(msgs.title);
    expect(screen.getByRole('button').textContent).toBe(msgs.continue);
    await userEvent.click(screen.getByRole('button'));
    expect((await screen.findByRole('alert')).textContent).toBe(msgs.invalid);
    await setLanguage('en');
  });
});

describe('InstancePicker : changement d\'instance depuis la connexion', () => {
  it("préremplit l'instance actuelle et propose Annuler (sans rien enregistrer)", async () => {
    await setLanguage('en');
    invoke.mockReset();
    const onCancel = vi.fn();
    render(<InstancePicker initialUrl="https://current.example" onCancel={onCancel} />);
    expect(screen.getByRole('textbox')).toHaveValue('https://current.example');
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onCancel).toHaveBeenCalledOnce();
    expect(invoke).not.toHaveBeenCalled();
  });

  it('sans onCancel, pas de bouton Annuler', () => {
    render(<InstancePicker />);
    expect(screen.queryByRole('button', { name: /cancel/i })).toBeNull();
  });
});
