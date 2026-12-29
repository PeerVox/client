// Stockage du jeton de session (JWT de l'instance d'accueil).
//
// Navigateur / Electron : `localStorage['backspace_token']`, inchangé.
// Tauri : trousseau de l'OS via les commandes Rust `token_store|load|delete`
// (clé = origine de l'instance) ; le jeton vit en mémoire pendant la session et
// n'est plus réécrit en clair. `localStorage` ne sert que de repli si le
// trousseau est indisponible, et de source de migration (ancienne session).
import { invoke } from '@tauri-apps/api/core';
import { homeOrigin } from './homeInstance';
import { isTauriShell } from './platform';

const KEY = 'backspace_token';
let memory: string | null = null;

function lsGet(): string | null {
  try { return localStorage.getItem(KEY); } catch { return null; }
}
function lsSet(token: string): void {
  try { localStorage.setItem(KEY, token); } catch { /* stockage indisponible */ }
}
function lsRemove(): void {
  try { localStorage.removeItem(KEY); } catch { /* stockage indisponible */ }
}

/** Lecture synchrone (en-têtes d'API) : mémoire d'abord sous Tauri, sinon localStorage. */
export function getSessionToken(): string | null {
  if (!isTauriShell()) return lsGet();
  return memory ?? lsGet();
}

/** Enregistre le jeton. Sous Tauri : trousseau, repli localStorage si le trousseau échoue. */
export function setSessionToken(token: string): void {
  if (!isTauriShell()) {
    lsSet(token);
    return;
  }
  memory = token;
  invoke('token_store', { origin: homeOrigin(), token })
    .then(() => lsRemove())
    .catch(() => lsSet(token));
}

/** Efface le jeton (mémoire, trousseau et ancien stockage). */
export function clearSessionToken(): void {
  lsRemove();
  if (!isTauriShell()) return;
  memory = null;
  invoke('token_delete', { origin: homeOrigin() }).catch(() => {});
}

/**
 * Au démarrage sous Tauri : charge le jeton du trousseau en mémoire. Un jeton
 * resté en localStorage (version précédente, ou repli) est migré vers le
 * trousseau puis effacé du localStorage ; si la migration échoue, il y reste.
 */
export async function loadSessionToken(): Promise<string | null> {
  if (!isTauriShell()) return lsGet();
  const origin = homeOrigin();
  let stored: string | null = null;
  try {
    stored = (await invoke<string | null>('token_load', { origin })) ?? null;
  } catch {
    stored = null;
  }
  if (stored) {
    memory = stored;
    lsRemove();
    return stored;
  }
  const legacy = lsGet();
  if (legacy) {
    memory = legacy;
    invoke('token_store', { origin, token: legacy }).then(() => lsRemove()).catch(() => {});
  }
  return memory;
}

/** Tests uniquement. */
export function resetSessionTokenForTests(): void {
  memory = null;
}
