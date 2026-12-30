import { afterEach, describe, expect, it, vi } from 'vitest';
import type { EngineLink } from './engine';
import { showFrames } from './view';

/** Lien factice : garde le rappel du slot pour livrer des images à la demande. */
function fakeLink() {
  let deliver: (frame: ArrayBuffer | null) => void = () => {};
  const sent: Array<Record<string, unknown>> = [];
  const link = {
    openSlot: (cb: (frame: ArrayBuffer | null) => void) => { deliver = cb; return 1; },
    closeSlot: vi.fn(),
    send: (_op: string, fields: Record<string, unknown>) => { sent.push(fields); },
  };
  return { link: link as unknown as EngineLink, sent, deliver: (f: ArrayBuffer | null) => deliver(f) };
}

describe('showFrames', () => {
  afterEach(() => vi.useRealTimers());

  it('ne mesure pas le canvas à chaque image, mais suit sa taille', () => {
    vi.useFakeTimers();
    const { link, sent, deliver } = fakeLink();
    const canvas = document.createElement('canvas');
    const measure = vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({ width: 320, height: 180 } as DOMRect);
    const stop = showFrames(link, { sid: 'TR_v' }, canvas);
    for (let i = 0; i < 10; i++) deliver(new ArrayBuffer(16));
    expect(sent).toHaveLength(11);
    expect(measure).toHaveBeenCalledTimes(1);

    measure.mockReturnValue({ width: 640, height: 360 } as DOMRect);
    vi.advanceTimersByTime(300);
    deliver(new ArrayBuffer(16));
    expect(measure).toHaveBeenCalledTimes(2);
    expect(sent.at(-1)).toMatchObject({ width: 640, height: 360 });
    stop();
  });
});
