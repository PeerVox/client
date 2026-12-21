/**
 * Sanitisation des URL ICE reçues du serveur LiveKit avant de les passer à
 * `RTCPeerConnection`.
 *
 * WebKitGTK (Tauri sous Linux/Arch) rejette une URL TURN dont la query contient
 * un second `?` — par exemple `turn:host?a=1?transport=tcp` — avec une
 * `SyntaxError` « Invalid TURN URL query string » (wk_RTCPeerConnection.cpp).
 * L'erreur est levée à la construction du `RTCPeerConnection`, ce qui casse toute
 * la connexion vocale LiveKit. Le correctif : normaliser la query pour ne
 * conserver qu'au plus un paramètre `transport` valide (`udp`|`tcp`), en
 * supprimant tout `?` imbriqué et tout paramètre invalide.
 *
 * Les URL STUN ne sont pas touchées (pas de restriction de query au niveau
 * constructeur WebKit). Les identifiants (`username`/`credential`) ne figurent
 * jamais dans une URL ICE ; cette fonction ne fait aucune redaction car elle ne
 * voit aucun secret.
 */

/** Schémas TURN : seuls ceux-ci ont une restriction de query côté WebKit. */
const TURN_SCHEMES = ['turn:', 'turns:'];

/** Valeurs de `transport` acceptées par WebKit (wk_GStreamerIceAgent.cpp). */
const VALID_TRANSPORTS = new Set(['udp', 'tcp']);

function isTurnScheme(raw: string): boolean {
  const lower = raw.trim().toLowerCase();
  return TURN_SCHEMES.some((scheme) => lower.startsWith(scheme));
}

/**
 * Extrait la valeur `transport` d'une query, en tolérant un `?` imbriqué
 * (le cas qui déclenche l'erreur WebKit). Retourne une valeur valide ou `null`.
 *
 * `search` est la query avec son `?` initial (ex. `?a=1?transport=tcp`).
 * On découpe sur `?` puis sur `&`, et on ne retient qu'un `transport=` dont la
 * valeur est valide.
 */
function extractTransport(search: string): string | null {
  const body = search.replace(/^\?/, '');
  for (const segment of body.split(/[?&]/)) {
    const match = /^transport=([^&?]*)$/i.exec(segment);
    const value = match?.[1]?.trim().toLowerCase();
    if (value && VALID_TRANSPORTS.has(value)) return value;
  }
  return null;
}

/**
 * Normalise une URL TURN. Retourne l'URL telle quelle si elle n'est pas TURN,
 * si elle est déjà conforme, ou si elle est imparsable (on ne peut rien corriger ;
 * la journalisation la signalera ailleurs).
 *
 * Règle WebKit : la query d'une URL TURN ne doit contenir qu'un paramètre
 * `transport` valide, sans `?` imbriqué. Toute autre query est reconstruite à
 * partir du chemin opaque (tout ce qui précède le premier `?`) + un seul
 * `?transport=` valide.
 */
export function sanitizeTurnUrl(raw: string): string {
  const original = raw.trim();
  if (!isTurnScheme(original)) return original;
  // Un fragment (`#…`) n'a aucun sens dans une URL ICE ; une query vide (`?` final)
  // est retirée (RC28 : formes limites jamais couvertes auparavant).
  const trimmed = original.replace(/#.*$/, '').replace(/\?$/, '');

  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return trimmed;
  }

  const search = url.search;
  if (!search) return trimmed;

  // Déjà conforme : `?transport=udp|tcp` seul (le regex exige la correspondance
  // complète, donc aucun `?` imbriqué ni paramètre supplémentaire).
  const conforms = /^transport=(udp|tcp)$/i.test(search.slice(1));
  if (conforms) return trimmed;

  const transport = extractTransport(search);
  // Base = tout ce qui précède le premier `?` (chemin opaque, sans query).
  const qIndex = trimmed.indexOf('?');
  const base = qIndex === -1 ? trimmed : trimmed.slice(0, qIndex);
  return transport ? `${base}?transport=${transport}` : base;
}

/**
 * Sanitise une liste de serveurs ICE : chaque URL turn:/turns: est normalisée,
 * les autres URLs (stun:) et les identifiants sont conservés tels quels.
 * `urls` peut être une chaîne ou un tableau (forme RTCIceServer).
 */
export function sanitizeIceServers(
  iceServers: Array<{ urls: string | string[]; username?: string; credential?: string }>,
): Array<{ urls: string | string[]; username?: string; credential?: string }> {
  return iceServers.map((server) => ({
    ...server,
    urls: Array.isArray(server.urls) ? server.urls.map((u) => sanitizeTurnUrl(u)) : sanitizeTurnUrl(server.urls),
  }));
}

/**
 * Sanitise un `RTCConfiguration` en place : remplace `iceServers` par sa version
 * normalisée. Retourne la configuration inchangée si elle n'a pas de `iceServers`.
 */
export function sanitizeRtcConfig(rtcConfig: RTCConfiguration | undefined): RTCConfiguration | undefined {
  if (!rtcConfig || !rtcConfig.iceServers) return rtcConfig;
  return {
    ...rtcConfig,
    iceServers: sanitizeIceServers(
      rtcConfig.iceServers as Array<{ urls: string | string[]; username?: string; credential?: string }>,
    ),
  };
}