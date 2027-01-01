import { describe, it, expect, afterEach, vi } from 'vitest';

vi.mock('@sapphi-red/web-noise-suppressor', () => ({
  RnnoiseWorkletNode: class {}, loadRnnoise: vi.fn(),
}));
import { AudioManager, type VoiceLevel } from './AudioManager';

describe('AudioManager voice level during a native call', () => {
  const am = AudioManager.getInstance();
  const gate = am as unknown as { reportGateLevel: (level: VoiceLevel) => void };
  afterEach(() => am.setNativeCall(false));

  it('keeps the engine level: the idle worklet reports silence in between', () => {
    am.setNativeCall(true);
    am.reportNativeLevel({ levelDb: -30, active: true });
    gate.reportGateLevel({ levelDb: -100, active: false });
    expect(am.getVoiceLevel()).toEqual({ levelDb: -30, active: true });
  });

  it('publishes the worklet level outside a native call', () => {
    const seen: VoiceLevel[] = [];
    const stop = am.onVoiceLevel((level) => seen.push(level));
    gate.reportGateLevel({ levelDb: -40, active: true });
    am.reportNativeLevel({ levelDb: -20, active: true });
    stop();
    expect(seen).toEqual([{ levelDb: -40, active: true }]);
  });
});
