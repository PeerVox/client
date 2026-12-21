/**
 * Journalisation de la configuration `RTCPeerConnection` avant et après
 * traitement, avec capture des erreurs de construction.
 *
 * Le frontend ne connaît pas les `iceServers` du serveur : le SDK LiveKit les
 * applique depuis la réponse de join (`RTCEngine.mjs` — mapping
 * `{urls, username, credential}`). La seule interception possible côté client
 * est donc un wrapper de `window.RTCPeerConnection`, installé au boot, qui :
 *
 *  1. journalise la configuration ICE reçue (identifiants redactés par
 *     `logDiagnostic`),
 *  2. applique `sanitizeRtcConfig` (correctif TURN WebKit) avant la construction,
 *  3. journalise la configuration après traitement,
 *  4. capture et journalise toute erreur levée par le constructeur natif
 *     (ex. `SyntaxError` « Invalid TURN URL query string » sous WebKitGTK),
 *     puis la re-lève.
 *
 * Le wrapper s'enchaîne sur la valeur courante de `window.RTCPeerConnection`
 * (éventuellement déjà shimmée par adapter.js au top-level de livekit-client,
 * branche safari) et reproduit son pattern : fonction ordinaire renvoyant
 * l'instance d'origine + `prototype` partagé, sinon `isBrowserSupported()`
 * (`'addTransceiver' in RTCPeerConnection.prototype`) échoue.
 */

import { sanitizeRtcConfig } from './iceSanitize';
import { logDiagnostic } from '../platform/diagnostics';

let installed = false;
let originalConstructor: typeof RTCPeerConnection | null = null;

export function installRtcDiagnostics(): void {
  if (installed) return;
  if (typeof window === 'undefined' || !window.RTCPeerConnection) return;
  installed = true;

  const Orig = window.RTCPeerConnection;
  originalConstructor = Orig;

  function DiagnosticPeerConnection(pcConfig?: RTCConfiguration): RTCPeerConnection {
    const sanitized = sanitizeRtcConfig(pcConfig);

    if (pcConfig?.iceServers) {
      logDiagnostic('rtc', 'config avant traitement', { iceServers: pcConfig.iceServers });
      logDiagnostic('rtc', 'config après traitement', { iceServers: sanitized?.iceServers });
    } else {
      logDiagnostic('rtc', 'config sans iceServers', { hasIceServers: false });
    }

    try {
      return new Orig(sanitized);
    } catch (err) {
      logDiagnostic('rtc', 'erreur constructeur RTCPeerConnection', {
        error: String(err),
        name: err instanceof Error ? err.name : typeof err,
      });
      throw err;
    }
  }

  DiagnosticPeerConnection.prototype = Orig.prototype;

  window.RTCPeerConnection = DiagnosticPeerConnection as unknown as typeof RTCPeerConnection;
}

/** Restaure le constructeur d'origine (pour les tests). */
export function resetRtcDiagnostics(): void {
  if (originalConstructor && typeof window !== 'undefined') {
    window.RTCPeerConnection = originalConstructor;
  }
  originalConstructor = null;
  installed = false;
}