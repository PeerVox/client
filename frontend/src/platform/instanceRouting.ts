// Routage vers l'instance configurée (Tauri, frontend embarqué).
//
// Le frontend upstream appelle l'instance en chemins relatifs (/api, /uploads,
// /ws) parce qu'Electron charge la page depuis l'instance. Embarqué, la page est
// `tauri://localhost` : on réécrit ces chemins vers l'origine d'instance
// configurée, au niveau fetch / XHR / WebSocket / src des médias, sans toucher
// aux composants. Le serveur répond en CORS réfléchi (packages/server/src/index.ts),
// le WebSocket n'est pas soumis au CORS.

const INSTANCE_PATHS = /^\/(api|uploads|ws)(\/|\?|$)/;

/** Réécrit `url` vers `instance` si c'est un chemin d'instance ; sinon inchangé. */
export function resolveInstanceUrl(url: string, instance: string, pageOrigin = window.location.origin): string {
  let path = url;
  if (/^[a-z][a-z0-9+.-]*:/i.test(url)) {
    let parsed: URL;
    try {
      parsed = new URL(url);
    } catch {
      return url;
    }
    const sameHost = parsed.host === new URL(pageOrigin).host;
    if (!sameHost) return url;
    path = parsed.pathname + parsed.search;
  } else if (!url.startsWith('/') || url.startsWith('//')) {
    return url;
  }
  if (!INSTANCE_PATHS.test(path)) return url;
  const base = path.startsWith('/ws') ? instance.replace(/^http/, 'ws') : instance;
  return base + path;
}

const MEDIA_TAGS = new Set(['IMG', 'VIDEO', 'AUDIO', 'SOURCE']);

/** Installe les redirections. Idempotent, sans effet sans instance. */
export function installInstanceRouting(instance: string): void {
  const w = window as Window & { __bsRouted?: boolean };
  if (w.__bsRouted) return;
  w.__bsRouted = true;
  const rewrite = (u: string) => resolveInstanceUrl(u, instance);

  const nativeFetch = window.fetch.bind(window);
  window.fetch = (input, init) => {
    if (typeof input === 'string') return nativeFetch(rewrite(input), init);
    if (input instanceof URL) return nativeFetch(rewrite(input.href), init);
    const target = rewrite(input.url);
    return nativeFetch(target === input.url ? input : new Request(target, input), init);
  };

  const nativeOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (this: XMLHttpRequest, method: string, url: string | URL, ...rest: unknown[]) {
    return (nativeOpen as (...a: unknown[]) => void).call(this, method, rewrite(String(url)), ...rest);
  } as typeof XMLHttpRequest.prototype.open;

  const NativeWS = window.WebSocket;
  window.WebSocket = class extends NativeWS {
    constructor(url: string | URL, protocols?: string | string[]) {
      super(rewrite(String(url)), protocols);
    }
  } as typeof WebSocket;

  // `img.src = url` / `new Image().src = url` / `audio.src = url` : la propriété
  // ne passe pas par setAttribute.
  for (const proto of [HTMLImageElement.prototype, HTMLMediaElement.prototype, HTMLSourceElement.prototype]) {
    const desc = Object.getOwnPropertyDescriptor(proto, 'src');
    if (!desc?.set || !desc.get) continue;
    const nativeSet = desc.set;
    Object.defineProperty(proto, 'src', {
      ...desc,
      set(this: HTMLElement, value: string) {
        nativeSet.call(this, rewrite(String(value)));
      },
    });
  }

  const nativeSetAttribute = Element.prototype.setAttribute;
  Element.prototype.setAttribute = function (this: Element, name: string, value: string) {
    if (name === 'src' && MEDIA_TAGS.has(this.tagName)) value = rewrite(value);
    return nativeSetAttribute.call(this, name, value);
  };
}
