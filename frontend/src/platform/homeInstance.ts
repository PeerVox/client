// Instance d'accueil du client.
//
// Upstream sert la page depuis l'instance : `window.location.origin/host`
// désigne donc « mon instance d'accueil ». Embarqué dans Tauri la page est
// `tauri://localhost`, ces valeurs sont fausses. Ce module est l'unique point
// de lecture : l'instance configurée si elle est connue (définie au démarrage
// par `bootInstance()`), sinon `window.location` (navigateur, Electron : le
// comportement upstream est inchangé).

let configured: URL | null = null;

/** Définit (ou efface avec `null`) l'instance configurée. URL invalide : ignorée. */
export function setHomeInstance(url: string | null): void {
  if (!url) {
    configured = null;
    return;
  }
  try {
    configured = new URL(url);
  } catch {
    configured = null;
  }
}

export function homeOrigin(): string {
  return configured ? configured.origin : window.location.origin;
}

export function homeHost(): string {
  return configured ? configured.host : window.location.host;
}

export function homeHostname(): string {
  return configured ? configured.hostname : window.location.hostname;
}
