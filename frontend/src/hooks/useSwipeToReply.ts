import { useRef, useState } from 'react';
import type React from 'react';

/** Movement before the gesture picks an axis, so a tap or a scroll stays one. */
const AXIS_LOCK_PX = 10;
/** Pull, in px, that triggers the reply when the finger lifts. */
export const SWIPE_REPLY_THRESHOLD_PX = 64;
const MAX_PULL_PX = 88;
/** The screen's left edge belongs to the shell's back swipe (useSwipeGesture). */
const EDGE_PX = 24;

interface SwipeToReplyOptions {
  enabled: boolean;
  onReply: () => void;
}

/**
 * Swipe a message to the right to reply (mobile). Returns the pull distance,
 * for the row's offset, and the touch handlers for the row. The row needs
 * `touch-action: pan-y`: the list keeps its vertical scroll and horizontal
 * moves reach these handlers.
 */
export function useSwipeToReply({ enabled, onReply }: SwipeToReplyOptions) {
  const start = useRef<{ x: number; y: number } | null>(null);
  const axis = useRef<'x' | 'y' | null>(null);
  const [pull, setPull] = useState(0);

  const reset = (): void => {
    start.current = null;
    axis.current = null;
    setPull(0);
  };

  const onTouchStart = (e: React.TouchEvent): void => {
    const touch = e.touches[0];
    start.current = enabled && e.touches.length === 1 && touch && touch.clientX > EDGE_PX
      ? { x: touch.clientX, y: touch.clientY }
      : null;
    axis.current = null;
  };

  const onTouchMove = (e: React.TouchEvent): void => {
    const touch = e.touches[0];
    if (!start.current || !touch || e.touches.length !== 1) return;
    const dx = touch.clientX - start.current.x;
    const dy = touch.clientY - start.current.y;
    if (!axis.current) {
      if (Math.max(Math.abs(dx), Math.abs(dy)) < AXIS_LOCK_PX) return;
      axis.current = dx > Math.abs(dy) ? 'x' : 'y';
    }
    if (axis.current === 'x') setPull(Math.min(Math.max(dx, 0), MAX_PULL_PX));
  };

  const onTouchEnd = (): void => {
    const triggered = axis.current === 'x' && pull >= SWIPE_REPLY_THRESHOLD_PX;
    reset();
    if (triggered) {
      navigator.vibrate?.(10);
      onReply();
    }
  };

  return {
    pull,
    handlers: { onTouchStart, onTouchMove, onTouchEnd, onTouchCancel: reset },
  };
}
