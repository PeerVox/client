import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { WhatsNewCard } from './WhatsNewCard';

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(window as unknown as Record<string, unknown>, '__TAURI_INTERNALS__');
});

describe('WhatsNewCard', () => {
  it('navigateur : lien vers les notes de version', () => {
    render(<WhatsNewCard state="current" version="1.13.0" />);
    expect(screen.getByRole('link').getAttribute('href')).toContain('/releases/tag/v1.13.0');
  });

  it('Tauri : la version s\'affiche, aucun lien de release', () => {
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    render(<WhatsNewCard state="current" version="1.13.0" />);
    expect(screen.queryByRole('link')).toBeNull();
    expect(screen.getByText(/1\.13\.0/)).toBeTruthy();
  });
});
