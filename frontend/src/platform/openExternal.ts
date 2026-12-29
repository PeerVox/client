import { invoke } from '@tauri-apps/api/core';
import { homeOrigin } from './homeInstance';
import { isTauriShell } from './platform';

/**
 * Ouvre une URL hors de l'application.
 *
 * Navigateur / Electron : `window.open` (comportement inchangé).
 * Tauri : `window.open` ne crée pas de fenêtre exploitable ; on passe par la
 * commande du plugin opener (`plugin:opener|open_url`, portée https/mailto/tel côté
 * capability). Les `<a target="_blank">` sont déjà interceptés par le script
 * injecté par le plugin ; ceci couvre les appels programmatiques.
 * Les URL relatives sont résolues sur l'instance d'accueil, jamais sur `tauri://`.
 */
/** Alignés sur la capability opener (https://*, mailto:*, tel:*) ; http: reste refusé. */
const ALLOWED_PROTOCOLS = new Set(['https:', 'mailto:', 'tel:']);

export function openExternal(url: string): void {
  if (!isTauriShell()) {
    window.open(url, '_blank', 'noopener');
    return;
  }
  let target: URL;
  try {
    target = new URL(url, homeOrigin());
  } catch {
    return;
  }
  if (!ALLOWED_PROTOCOLS.has(target.protocol)) return;
  invoke('plugin:opener|open_url', { url: target.href }).catch(() => {});
}
