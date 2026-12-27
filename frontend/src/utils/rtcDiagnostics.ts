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

/**
 * RC29 — logs LiveKit réels : l'offre publiée par WebKitGTK (webrtcbin) n'a aucune
 * ligne `a=group:BUNDLE` et un `ice-ufrag` distinct par section m=, d'où le rejet
 * serveur « SetRemoteDescription called with multiple conflicting ice-ufrag values ».
 * livekit-client ne fixe pas `bundlePolicy` (défaut « balanced »). Sous Linux on
 * demande `max-bundle` quand l'appelant n'a rien choisi (WebKitGTK uniquement :
 * Windows/macOS non modifiés).
 */
export function isLinuxDesktop(): boolean {
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  return /linux/i.test(ua) && !/android/i.test(ua);
}

function withMaxBundle(config: RTCConfiguration | undefined): RTCConfiguration | undefined {
  if (!config || config.bundlePolicy || !isLinuxDesktop()) return config;
  return { ...config, bundlePolicy: 'max-bundle' };
}

// WebKitGTK 2.54.5 + librice 0.4.3 : segfault natif dès qu'un serveur TURN est transmis
// (reproduit en RC30 puis RC35). TURN/TURNS retirés (STUN conservé) ;
// `VITE_WEBKIT_SKIP_TURN=0` à la compilation pour tester une librice corrigée.
function prepareConfig(config: RTCConfiguration | undefined, webkitGtk: boolean) {
  const clean = sanitizeRtcConfig(config, webkitGtk);
  if (!webkitGtk || !clean?.iceServers || import.meta.env.VITE_WEBKIT_SKIP_TURN === '0') return clean;

  // Chaque TURN UDP devient un STUN (même hôte et port) : sans aucun serveur,
  // WebKitGTK ne découvre pas son adresse publique et la connexion échoue derrière un NAT.
  const iceServers = clean.iceServers.flatMap(server => {
    const urls = [server.urls].flat().flatMap(url => {
      if (/^turns:/i.test(url)) return [];
      return /^turn:/i.test(url) ? [url.replace(/^turn:/i, 'stun:').split('?')[0]!] : [url];
    });
    return urls.length ? [{ urls }] : [];
  });
  return { ...clean, iceServers };
}

let installed = false;
let originalConstructor: typeof RTCPeerConnection | null = null;

export function installRtcDiagnostics(): void {
  if (installed) return;
  if (typeof window === 'undefined' || !window.RTCPeerConnection) return;
  installed = true;

  const Orig = window.RTCPeerConnection;
  originalConstructor = Orig;

  function DiagnosticPeerConnection(pcConfig?: RTCConfiguration): RTCPeerConnection {
    const webkitGtk = isLinuxDesktop() && /AppleWebKit/i.test(navigator.userAgent)
      && !/Chrome|Chromium/i.test(navigator.userAgent);
    const sanitized = withMaxBundle(prepareConfig(pcConfig, webkitGtk));

    if (pcConfig?.iceServers) {
      logDiagnostic('rtc', 'config avant traitement', { iceServers: pcConfig.iceServers });
      logDiagnostic('rtc', 'config après traitement', {
        iceServers: sanitized?.iceServers,
        bundlePolicy: sanitized?.bundlePolicy,
      });
    } else {
      logDiagnostic('rtc', 'config sans iceServers', { hasIceServers: false });
    }

    try {
      const pc = new Orig(sanitized);
      if (isLinuxDesktop() && typeof pc.setConfiguration === 'function') {
        // LiveKit renouvelle les serveurs ICE sans répéter la politique BUNDLE.
        // WebKit interprète son absence comme « balanced », même après max-bundle.
        const bundlePolicy = sanitized?.bundlePolicy ?? 'balanced';
        const setConfiguration = pc.setConfiguration.bind(pc);
        pc.setConfiguration = (config) => {
          // WebKitGTK applique une configuration en arrêtant toute la connexion (webrtcbin
          // repasse à READY) : les canaux de données se ferment et l'offre suivante abat le
          // processus d'affichage. LiveKit l'appelle à chaque reprise du signal ; une
          // connexion déjà négociée garde donc sa configuration.
          if (webkitGtk && pc.localDescription) {
            logDiagnostic('rtc', 'setConfiguration ignoré : connexion déjà négociée');
            return;
          }
          setConfiguration({ ...prepareConfig(config, webkitGtk), bundlePolicy });
        };
      }
      return pc;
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