import { afterEach, describe, expect, it, vi } from 'vitest';
import { removeAppServiceWorker } from './serviceWorkerCleanup';

afterEach(() => {
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, 'serviceWorker');
});

describe('removeAppServiceWorker', () => {
  it("désinscrit le worker de l'interface et son cache, pas celui des notifications", async () => {
    const app = { scope: 'http://tauri.localhost/', unregister: vi.fn().mockResolvedValue(true) };
    const push = { scope: 'http://tauri.localhost/__push/x/', unregister: vi.fn() };
    Object.defineProperty(navigator, 'serviceWorker', {
      configurable: true,
      value: { getRegistrations: async () => [app, push] },
    });
    const remove = vi.fn().mockResolvedValue(true);
    vi.stubGlobal('caches', { keys: async () => ['workbox-precache-v2-x', 'autre'], delete: remove });
    await removeAppServiceWorker();
    expect(app.unregister).toHaveBeenCalledOnce();
    expect(push.unregister).not.toHaveBeenCalled();
    expect(remove.mock.calls).toEqual([['workbox-precache-v2-x']]);
  });

  it('ne fait rien sans service workers', async () => {
    await expect(removeAppServiceWorker()).resolves.toBeUndefined();
  });
});
