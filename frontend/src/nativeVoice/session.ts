import { invoke } from '@tauri-apps/api/core';
import { AudioManager } from '../audio/AudioManager';
import { resolveVoiceGateConfig } from '../audio/voiceGate';
import { logDiagnostic } from '../platform/diagnostics';
import { isElectronMac, isMobileOs, isTauriShell } from '../platform/platform';
import { useVoiceStore } from '../stores/voiceStore';
import { STREAM_OUTPUT_FOLLOW_VOICE } from '../utils/outputDeviceIds';
import { isWebKitGtk } from '../utils/webkitGtk';
import { EngineLink } from './engine';

let link: EngineLink | null = null;
let opening: Promise<EngineLink | null> | null = null;

/** Le moteur, s'il est joint. `null` : les appels passent par WebRTC dans la WebView. */
export function nativeEngine(): EngineLink | null {
  return link?.alive ? link : null;
}

/** Applications livrées avec le moteur : Linux et macOS (un iPhone se dit aussi « darwin »). */
function hasNativeEngine(): boolean {
  return isTauriShell() && (isWebKitGtk() || (isElectronMac() && !isMobileOs()));
}

/** Démarre le moteur au besoin (application Linux ou macOS) ; `null` s'il est indisponible. */
export function ensureNativeEngine(): Promise<EngineLink | null> {
  if (nativeEngine()) return Promise.resolve(link);
  if (!hasNativeEngine()) return Promise.resolve(null);
  opening ??= (async () => {
    try {
      // Un moteur qui ne démarre pas ne doit pas retenir l'appel.
      const timeout = new Promise<never>((_, reject) => setTimeout(() => reject(new Error('timeout')), 10_000));
      link = await EngineLink.open(await Promise.race([invoke<string>('voice_engine'), timeout]));
      logDiagnostic('voice', 'moteur natif prêt');
      return link;
    } catch (err) {
      logDiagnostic('voice', 'moteur natif indisponible, appel par la WebView', { error: String(err) });
      return null;
    } finally {
      opening = null;
    }
  })();
  return opening;
}

/** Nom affiché d'un périphérique : le moteur ne connaît pas les identifiants de la WebView. */
export async function deviceLabel(id: string | null, kind: MediaDeviceKind): Promise<string | null> {
  if (!id || id === 'default') return null;
  const devices = await navigator.mediaDevices.enumerateDevices().catch(() => []);
  return devices.find((d) => d.kind === kind && d.deviceId === id)?.label || null;
}

async function currentSettings(): Promise<Record<string, unknown>> {
  const s = useVoiceStore.getState();
  const gate = resolveVoiceGateConfig({
    enabled: s.voiceGateEnabled,
    thresholdDb: s.voiceGateThresholdDb,
    pushToTalk: s.pttActive,
  });
  const separate = s.streamOutputDeviceId !== STREAM_OUTPUT_FOLLOW_VOICE;
  return {
    input: await deviceLabel(s.inputDeviceId, 'audioinput'),
    output: await deviceLabel(s.outputDeviceId, 'audiooutput'),
    streamOutput: separate ? await deviceLabel(s.streamOutputDeviceId, 'audiooutput') : null,
    separateStream: separate,
    echoCancellation: s.echoCancellation,
    noiseSuppression: s.noiseSuppression && !s.rnnoiseEnabled,
    autoGainControl: s.autoGainControl,
    rnnoise: s.rnnoiseEnabled,
    inputGain: s.inputVolume / 100,
    thresholdDb: gate.thresholdDb,
    gating: gate.gating,
  };
}

/**
 * Tient les réglages de son du moteur égaux à ceux de l'interface pendant un appel, et
 * laisse le micro au moteur. Rend la fonction qui y met fin.
 */
export async function followAudioSettings(engine: EngineLink): Promise<() => void> {
  AudioManager.getInstance().setNativeCall(true);
  let sent = '';
  let queue: Promise<void> = Promise.resolve();
  const push = () => {
    queue = queue
      .then(async () => {
        const settings = await currentSettings();
        const text = JSON.stringify(settings);
        if (text === sent) return;
        sent = text;
        await engine.request('audio', { settings });
      })
      .catch((err: unknown) => console.warn('[VOICE] Audio settings refused:', err));
    return queue;
  };
  await push();
  const stop = useVoiceStore.subscribe((next, previous) => {
    const changed = ([
      'inputDeviceId', 'outputDeviceId', 'streamOutputDeviceId', 'echoCancellation', 'noiseSuppression',
      'autoGainControl', 'rnnoiseEnabled', 'inputVolume', 'voiceGateEnabled', 'voiceGateThresholdDb', 'pttActive',
    ] as const).some((key) => next[key] !== previous[key]);
    if (changed) void push();
  });
  return () => {
    stop();
    AudioManager.getInstance().setNativeCall(false);
  };
}

/** Niveau (dBFS) des voix distantes, par identité, depuis le dernier relevé. */
let remoteLevels: Record<string, number> = {};

export function setRemoteLevels(levels: Record<string, number>): void {
  remoteLevels = levels;
}

export function remoteLevel(identity: string): number {
  return remoteLevels[identity] ?? -Infinity;
}
