import { afterEach, describe, expect, it, vi } from 'vitest';
import { cameraFacing, flipTarget, listCameras, uniqueFacing } from './cameraDevices';

const camera = (deviceId: string, label: string, facingMode?: string[]): MediaDeviceInfo =>
  ({
    deviceId, label, kind: 'videoinput', groupId: '',
    ...(facingMode ? { getCapabilities: () => ({ facingMode }) } : {}),
  }) as unknown as MediaDeviceInfo;

const androidFront = camera('a1', 'camera2 1, facing front');
const androidBack = camera('a0', 'camera2 0, facing back');

afterEach(() => vi.unstubAllGlobals());

describe('cameraFacing', () => {
  it('reads the capabilities first, then the Android and iOS labels', () => {
    expect(cameraFacing(camera('x', 'whatever', ['environment']))).toBe('back');
    expect(cameraFacing(camera('x', 'Back Camera', ['user']))).toBe('front');
    expect(cameraFacing(androidFront)).toBe('front');
    expect(cameraFacing(androidBack)).toBe('back');
    expect(cameraFacing(camera('x', 'Caméra arrière'))).toBe('back');
    expect(cameraFacing(camera('x', 'Front Camera'))).toBe('front');
    expect(cameraFacing(camera('x', 'HD Pro Webcam C920'))).toBeNull();
  });
});

describe('uniqueFacing', () => {
  it('names a side only when no other camera shares it', () => {
    const ultraWide = camera('a2', 'camera2 2, facing back');
    const devices = [androidFront, androidBack, ultraWide];
    expect(uniqueFacing(androidFront, devices)).toBe('front');
    expect(uniqueFacing(androidBack, devices)).toBeNull();
  });
});

describe('flipTarget', () => {
  it('goes to the first camera facing the other way', () => {
    const ultraWide = camera('a2', 'camera2 2, facing back');
    expect(flipTarget([androidFront, androidBack, ultraWide], 'a1')).toBe('a0');
    expect(flipTarget([androidFront, androidBack, ultraWide], 'a2')).toBe('a1');
  });

  it('swaps two cameras of unknown facing, and has nothing to flip to otherwise', () => {
    const one = camera('w1', 'Webcam 1');
    const two = camera('w2', 'Webcam 2');
    expect(flipTarget([one, two], 'w1')).toBe('w2');
    expect(flipTarget([one], 'w1')).toBeNull();
    expect(flipTarget([one, two, camera('w3', 'Webcam 3')], 'w1')).toBeNull();
  });
});

describe('listCameras', () => {
  it('keeps selectable video inputs once each, without the ids hidden before the grant', async () => {
    const devices = [
      { kind: 'audioinput', deviceId: 'mic' },
      { kind: 'videoinput', deviceId: '' },
      androidFront,
      androidFront,
      androidBack,
    ];
    vi.stubGlobal('navigator', { mediaDevices: { enumerateDevices: vi.fn().mockResolvedValue(devices) } });
    expect((await listCameras()).map((d) => d.deviceId)).toEqual(['a1', 'a0']);
  });
});
