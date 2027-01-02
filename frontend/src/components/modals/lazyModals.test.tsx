import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { useUIStore } from '../../stores/uiStore';
import { lazyModal } from './lazyModals';

const open = (name: string) => act(() => useUIStore.getState().openModal(name as never));
const close = () => act(() => useUIStore.getState().closeModal());

function Draft() {
  const isOpen = useUIStore((s) => s.activeModal === 'createSpace');
  return <input aria-label="draft" hidden={!isOpen} />;
}

afterEach(() => {
  close();
  vi.restoreAllMocks();
});

describe('lazyModal', () => {
  it('loads on the first opening only, and keeps the modal mounted after it closes', async () => {
    const load = vi.fn(async () => ({ Draft }));
    const LazyDraft = lazyModal('createSpace', load, (m) => m.Draft);
    render(<LazyDraft />);
    expect(load).not.toHaveBeenCalled();

    open('createSpace');
    fireEvent.change(await screen.findByLabelText('draft'), { target: { value: 'half-filled' } });
    close();
    open('createSpace');
    expect(screen.getByLabelText('draft')).toHaveValue('half-filled');
    expect(load).toHaveBeenCalledTimes(1);
  });

  it('says so in a closable dialog when the modal cannot be loaded', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const LazyDraft = lazyModal('createSpace', () => Promise.reject(new Error('gone')), () => Draft);
    render(<><p>rest of the app</p><LazyDraft /></>);
    open('createSpace');
    expect(await screen.findByRole('button', { name: /reload/i })).toBeTruthy();
    expect(screen.getByText('rest of the app')).toBeTruthy();
    close();
    expect(screen.queryByRole('button', { name: /reload/i })).toBeNull();
  });
});
