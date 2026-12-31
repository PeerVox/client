export type CameraFacing = 'front' | 'back';

/**
 * Video inputs, without duplicates. Before the camera is granted, browsers
 * may hide device ids (empty string): those entries are not selectable and
 * are dropped, so the list only fills once the camera has been allowed.
 */
export async function listCameras(): Promise<MediaDeviceInfo[]> {
  const all = await navigator.mediaDevices.enumerateDevices();
  const seen = new Set<string>();
  return all.filter((device) => {
    if (device.kind !== 'videoinput' || !device.deviceId || seen.has(device.deviceId)) return false;
    seen.add(device.deviceId);
    return true;
  });
}

const FRONT_LABEL = /front|user|facetime|avant/i;
const BACK_LABEL = /back|rear|environment|arri[eè]re/i;

/**
 * Which side of a phone the camera films from: the device's capabilities when
 * the WebView exposes them (Android Chrome), else its label ("camera2 1, facing
 * front" on Android, "Front Camera" or "Caméra avant" on iOS). Null when unknown,
 * as for most desktop webcams.
 */
export function cameraFacing(device: MediaDeviceInfo): CameraFacing | null {
  const capabilities = (device as MediaDeviceInfo & {
    getCapabilities?: () => { facingMode?: string[] };
  }).getCapabilities?.();
  const mode = capabilities?.facingMode?.[0];
  if (mode === 'user') return 'front';
  if (mode === 'environment') return 'back';
  if (FRONT_LABEL.test(device.label)) return 'front';
  if (BACK_LABEL.test(device.label)) return 'back';
  return null;
}

/**
 * The device's facing when no other camera in `devices` shares it, for a
 * "Front camera" / "Back camera" name. Null when ambiguous (some phones have
 * several back cameras) or unknown: callers then show the device's label.
 */
export function uniqueFacing(device: MediaDeviceInfo, devices: MediaDeviceInfo[]): CameraFacing | null {
  const facing = cameraFacing(device);
  return facing && devices.filter((other) => cameraFacing(other) === facing).length === 1 ? facing : null;
}

/**
 * The camera to switch to from `currentId`: the first one facing the other
 * way. With two cameras of unknown facing, the other one. Null when there is
 * nothing to flip to.
 */
export function flipTarget(devices: MediaDeviceInfo[], currentId: string | null): string | null {
  const current = devices.find((device) => device.deviceId === currentId);
  const facing = current ? cameraFacing(current) : null;
  if (facing) {
    const other = devices.find((device) => {
      const side = cameraFacing(device);
      return side !== null && side !== facing;
    });
    if (other) return other.deviceId;
  }
  if (devices.length === 2) {
    return devices.find((device) => device.deviceId !== currentId)?.deviceId ?? null;
  }
  return null;
}
