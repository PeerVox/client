import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SWIPE_REPLY_THRESHOLD_PX, useSwipeToReply } from './useSwipeToReply';

function Harness({ enabled = true, onReply }: { enabled?: boolean; onReply: () => void }) {
  const { pull, handlers } = useSwipeToReply({ enabled, onReply });
  return <div data-testid="row" data-pull={pull} {...handlers} />;
}

const at = (x: number, y = 100) => ({ touches: [{ clientX: x, clientY: y }] });

function swipe(row: HTMLElement, from: number, to: number, y = 100) {
  fireEvent.touchStart(row, at(from));
  fireEvent.touchMove(row, at(from + 12, 100));
  fireEvent.touchMove(row, at(to, y));
}

afterEach(cleanup);

describe('useSwipeToReply', () => {
  it('replies when the row is pulled past the threshold, and springs back', () => {
    const onReply = vi.fn();
    render(<Harness onReply={onReply} />);
    const row = screen.getByTestId('row');

    swipe(row, 100, 100 + SWIPE_REPLY_THRESHOLD_PX + 5);
    expect(Number(row.dataset.pull)).toBeGreaterThanOrEqual(SWIPE_REPLY_THRESHOLD_PX);
    fireEvent.touchEnd(row);

    expect(onReply).toHaveBeenCalledTimes(1);
    expect(row.dataset.pull).toBe('0');
  });

  it('does not reply on a short pull', () => {
    const onReply = vi.fn();
    render(<Harness onReply={onReply} />);
    const row = screen.getByTestId('row');

    swipe(row, 100, 100 + SWIPE_REPLY_THRESHOLD_PX - 10);
    fireEvent.touchEnd(row);

    expect(onReply).not.toHaveBeenCalled();
  });

  it('leaves a vertical scroll alone', () => {
    const onReply = vi.fn();
    render(<Harness onReply={onReply} />);
    const row = screen.getByTestId('row');

    fireEvent.touchStart(row, at(100, 100));
    fireEvent.touchMove(row, at(103, 140));
    fireEvent.touchMove(row, at(200, 160));
    fireEvent.touchEnd(row);

    expect(row.dataset.pull).toBe('0');
    expect(onReply).not.toHaveBeenCalled();
  });

  it('ignores a swipe from the screen edge (back gesture) and when disabled', () => {
    const onReply = vi.fn();
    const { rerender } = render(<Harness onReply={onReply} />);
    const row = screen.getByTestId('row');

    swipe(row, 5, 150);
    fireEvent.touchEnd(row);

    rerender(<Harness enabled={false} onReply={onReply} />);
    swipe(row, 100, 200);
    fireEvent.touchEnd(row);

    expect(onReply).not.toHaveBeenCalled();
  });

  it('does not pull to the left', () => {
    const onReply = vi.fn();
    render(<Harness onReply={onReply} />);
    const row = screen.getByTestId('row');

    fireEvent.touchStart(row, at(200));
    fireEvent.touchMove(row, at(120));

    expect(row.dataset.pull).toBe('0');
  });
});
