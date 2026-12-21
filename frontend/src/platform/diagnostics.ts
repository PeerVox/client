// Journalisation persistante des erreurs JavaScript et de la configuration ICE.
//
// Sous Tauri (WebKitGTK), les erreurs du renderer (uncaught, rejections,
// console.error) et la configuration `RTCPeerConnection` avant/après traitement
// sont envoyées via la commande Rust `diagnostics_log` et ajoutées en JSON-lines
// dans le dossier de log de l'application. Hors Tauri (navigateur pur, tests),
// tout est no-op : aucune commande n'existe.
//
// Aucun identifiant TURN ni jeton ne figure jamais dans les entrées : la
// redaction (`redactSecrets`) masque les champs sensibles et les motifs de
// secret (JWT, `token=`/`credential=`) avant l'envoi.

import { invoke } from '@tauri-apps/api/core';
import { isTauriShell } from './platform';

/** Une entrée de diagnostic, telle qu'elle est sérialisée en JSON-lines côté Rust. */
export interface DiagnosticEntry {
  ts: string;
  source: string;
  message: string;
  detail?: unknown;
}

/** Clés dont la valeur est un secret : masquée plutôt que journalisée. */
const SECRET_KEYS = new Set([
  'username', 'credential', 'token', 'password', 'secret',
  'authorization', 'apikey', 'api_key',
]);

/** Motifs de secret dans du texte libre : JWT et paramètres d'URL sensibles. */
const JWT_PATTERN = /\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\b/g;
const QUERY_SECRET_PATTERN = /((?:[?&])?(?:token|credential|username|password)=)[^&\s]+/gi;

function redactString(text: string): string {
  return text.replace(JWT_PATTERN, '[jwt]').replace(QUERY_SECRET_PATTERN, '$1[redacted]');
}

/**
 * Redaction récursive : masque les valeurs des clés sensibles, les JWT et les
 * paramètres d'URL sensibles. Les objets sont traversés sans les modifier sur
 * place (une copie est produite). Profondeur bornée pour éviter les cycles.
 */
export function redactSecrets(value: unknown, depth = 0): unknown {
  if (depth > 6) return '[profond]';
  if (value === null) return null;
  if (typeof value === 'string') return redactString(value);
  if (typeof value !== 'object') return value;
  if (Array.isArray(value)) return value.map((v) => redactSecrets(v, depth + 1));
  const out: Record<string, unknown> = {};
  for (const [key, val] of Object.entries(value as Record<string, unknown>)) {
    out[key] = SECRET_KEYS.has(key.toLowerCase()) ? '[redacted]' : redactSecrets(val, depth + 1);
  }
  return out;
}

/** Convertit une valeur inconnue en texte lisible pour la journalisation. */
export function describeUnknown(value: unknown): string {
  if (value instanceof Error) return `${value.name}: ${value.message}`;
  if (typeof value === 'string') return value;
  if (value === null || value === undefined) return String(value);
  try {
    return JSON.stringify(value) ?? String(value);
  } catch {
    return String(value);
  }
}

/**
 * Journalise une entrée de diagnostic. No-op hors Tauri (pas de commande Rust).
 * Fire-and-forget : une erreur d'envoi ne doit jamais propager.
 */
export function logDiagnostic(source: string, message: string, detail?: unknown): void {
  if (!isTauriShell()) return;
  const entry: DiagnosticEntry = {
    ts: new Date().toISOString(),
    source,
    message: redactString(message),
    detail: redactSecrets(detail),
  };
  void invoke('diagnostics_log', { entry }).catch(() => {});
}

let installed = false;
let originalConsoleError: typeof console.error | null = null;

/**
 * Installe les captureurs d'erreurs globaux (idempotent). À appeler au boot,
 * avant tout autre code qui pourrait lever. Les captureurs sont ajoutés une fois ;
 * le patch de `console.error` préserve l'appel original.
 */
export function installDiagnostics(): void {
  if (installed) return;
  installed = true;

  window.addEventListener('error', (event) => {
    logDiagnostic('onerror', event.message, {
      filename: event.filename,
      lineno: event.lineno,
      colno: event.colno,
    });
  });

  window.addEventListener('unhandledrejection', (event) => {
    logDiagnostic('unhandledrejection', describeUnknown(event.reason));
  });

  originalConsoleError = console.error;
  console.error = (...args: unknown[]) => {
    originalConsoleError?.apply(console, args);
    logDiagnostic('console.error', args.map(describeUnknown).join(' '));
  };
}

/** Rétablit `console.error` d'origine et désactive le guard (pour les tests). */
export function resetDiagnostics(): void {
  if (originalConsoleError) {
    console.error = originalConsoleError;
    originalConsoleError = null;
  }
  installed = false;
}