// Contrôleur de mise à jour Tauri : commandes Rust `update_*` (src-tauri/src/updater.rs),
// événement `updater-download`, redémarrage par le plugin process.
//
// Il reconstitue le même instantané que le processus principal Electron
// (`DesktopUpdateSnapshot`), validé par `coerceSnapshot`, de sorte que
// `updateStore` et les composants n'ont pas de chemin spécifique à Tauri.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { relaunch } from '@tauri-apps/plugin-process';
import { coerceSnapshot } from '../stores/updateStore';
import { isMobileOs } from './platform';

export type UpdateChannel = 'stable' | 'preview';

/** Résultat d'une vérification (`rid` : ressource `Update` côté Rust, null si à jour). */
export interface UpdateCheck {
  rid: number | null;
  currentVersion: string;
  available: boolean;
  version?: string;
  date?: string;
  body?: string;
}

type Listener = (snapshot: DesktopUpdateSnapshot) => void;

const DISMISSED_KEY = 'backspace.update.dismissedVersion';

// Android : l'APK est téléchargé puis confié à l'installeur du système, sans
// relance par l'application. « Plus tard » n'est pas retenu : la mise à jour est
// proposée de nouveau à chaque vérification (au lancement, puis toutes les 4 h).

function readDismissed(): string | null {
  if (isMobileOs()) return null;
  try {
    return localStorage.getItem(DISMISSED_KEY);
  } catch {
    return null;
  }
}

let snapshot: DesktopUpdateSnapshot = {
  capability: 'auto',
  dismissedVersion: readDismissed(),
  status: { phase: 'idle' },
};
let pendingRid: number | null = null;
/** Mise à jour installée dont le redémarrage a été refusé (vocal) : un nouvel appel relance seulement. */
let awaitingRestart = false;
const listeners = new Set<Listener>();

function publish(status: DesktopUpdateStatus, dismissedVersion = snapshot.dismissedVersion): void {
  const next = coerceSnapshot({ capability: snapshot.capability, dismissedVersion, status });
  if (next === null) return;
  snapshot = next;
  listeners.forEach((listener) => listener(snapshot));
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function getSnapshot(): DesktopUpdateSnapshot {
  return snapshot;
}

export function subscribe(listener: Listener): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** L'utilisateur écarte cette version : retenu pour la session et les suivantes. */
export function dismiss(version: string): void {
  if (isMobileOs()) {
    publish(snapshot.status, version);
    return;
  }
  try {
    localStorage.setItem(DISMISSED_KEY, version);
  } catch {
    // Sans stockage, l'abandon ne vaut que pour la session.
  }
  publish(snapshot.status, version);
}

export async function getChannel(): Promise<UpdateChannel> {
  const raw = await invoke<string>('update_get_channel');
  return raw === 'preview' ? 'preview' : 'stable';
}

export async function setChannel(channel: UpdateChannel): Promise<void> {
  await invoke('update_set_channel', { channel });
}

/**
 * Cherche une mise à jour sur le canal (canal enregistré si omis). Une mise à
 * jour trouvée est annoncée « ready » : `installUpdate` la télécharge, l'installe
 * puis relance, le téléchargement ne se faisant qu'à la demande.
 */
export async function checkForUpdates(channel?: UpdateChannel): Promise<UpdateCheck> {
  publish({ phase: 'checking' });
  try {
    const raw = await invoke<Record<string, unknown>>('update_check', { channel: channel ?? (await getChannel()) });
    const rid = typeof raw.rid === 'number' ? raw.rid : null;
    const version = typeof raw.version === 'string' ? raw.version : undefined;
    const result: UpdateCheck = {
      rid,
      currentVersion: typeof raw.currentVersion === 'string' ? raw.currentVersion : '',
      available: rid !== null && version !== undefined,
      version,
      date: typeof raw.date === 'string' ? raw.date : undefined,
      body: typeof raw.body === 'string' ? raw.body : undefined,
    };
    pendingRid = result.available ? rid : null;
    awaitingRestart = false;
    publish(
      result.available && version ? { phase: 'ready', version } : { phase: 'up-to-date', checkedAt: Date.now() },
      isMobileOs() ? null : snapshot.dismissedVersion,
    );
    return result;
  } catch (error) {
    pendingRid = null;
    publish({ phase: 'failed', version: null, message: errorMessage(error) });
    throw error;
  }
}

const FIRST_CHECK_MS = 10_000;
const CHECK_EVERY_MS = 4 * 60 * 60 * 1000;

/** Vérification sans demande de l'utilisateur : un échec ne change rien à l'affichage. */
async function checkInBackground(): Promise<void> {
  const status = snapshot.status;
  const rid = pendingRid;
  if (status.phase === 'checking' || status.phase === 'downloading' || awaitingRestart) return;
  try {
    await checkForUpdates();
  } catch {
    pendingRid = rid;
    publish(status);
  }
}

/** Comme le client Electron : 10 s après le démarrage, puis toutes les 4 heures. */
export function startAutoChecks(): () => void {
  const first = setTimeout(() => void checkInBackground(), FIRST_CHECK_MS);
  const every = setInterval(() => void checkInBackground(), CHECK_EVERY_MS);
  return () => {
    clearTimeout(first);
    clearInterval(every);
  };
}

/** Vrai si le client est en session vocale directe (voiceStore chargé à la demande : pas de cycle d'import). */
async function inVoiceSession(): Promise<boolean> {
  const { useVoiceStore, hasVoiceSession } = await import('../stores/voiceStore');
  return hasVoiceSession(useVoiceStore.getState());
}

async function refuseDuringVoice(): Promise<void> {
  if (!(await inVoiceSession())) return;
  const { default: i18n } = await import('../i18n');
  throw new Error(i18n.t('settings:desktop.updates.voiceBlocked'));
}

/**
 * Télécharge, installe puis relance. Refusé (sans rien interrompre) pendant une
 * session vocale directe, avant l'installation et encore avant le redémarrage.
 */
export async function installUpdate(): Promise<void> {
  const rid = pendingRid;
  const status = snapshot.status;
  if (status.phase !== 'ready') return;
  const version = status.version;

  await refuseDuringVoice();
  if (awaitingRestart) {
    await relaunch();
    return;
  }
  if (rid === null) return;

  let downloaded = 0;
  let lastPercent = -1;
  publish({ phase: 'downloading', version, percent: 0, bytesPerSecond: 0 });
  const unlisten = await listen<{ event: string; data?: { chunk?: number; total?: number | null } }>(
    'updater-download',
    ({ payload }) => {
      if (payload.event !== 'Progress') return;
      downloaded += payload.data?.chunk ?? 0;
      const total = payload.data?.total;
      const percent = total ? Math.min(100, Math.round((downloaded / total) * 100)) : 0;
      if (percent === lastPercent) return;
      lastPercent = percent;
      publish({ phase: 'downloading', version, percent, bytesPerSecond: 0 });
    },
  );
  if (isMobileOs()) {
    try {
      // Rend la main une fois l'installeur d'Android ouvert ; s'il est annulé,
      // la mise à jour reste proposée.
      await invoke('update_install', { rid });
      publish({ phase: 'ready', version });
    } catch (error) {
      publish({ phase: 'ready', version });
      throw error;
    } finally {
      unlisten();
    }
    return;
  }
  let installed = false;
  try {
    await invoke('update_install', { rid });
    installed = true;
    awaitingRestart = true;
    pendingRid = null;
    await refuseDuringVoice();
    await relaunch();
  } catch (error) {
    // Installée mais pas relancée (vocal rejoint entre-temps) : reste « ready ».
    publish(installed ? { phase: 'ready', version } : { phase: 'failed', version, message: errorMessage(error) });
    throw error;
  } finally {
    unlisten();
  }
}
