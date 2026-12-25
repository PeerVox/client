/**
 * Sous Tauri, l'interface est dans le binaire : le service worker de la version web n'apporte
 * rien et peut resservir l'interface d'avant une mise à jour. Upstream compte sur Electron
 * pour l'effacer à chaque lancement ; ici, on le désinscrit. `sw.js` reste publié : c'est lui
 * qui fait passer un ancien client, encore servi par son cache, à cette version.
 */
export async function removeAppServiceWorker(): Promise<void> {
  try {
    const registrations = (await navigator.serviceWorker?.getRegistrations()) ?? [];
    const own = registrations.filter((r) => new URL(r.scope).pathname === '/');
    if (own.length === 0) return;
    await Promise.all(own.map((r) => r.unregister()));
    const names = await caches.keys();
    await Promise.all(names.filter((n) => n.startsWith('workbox-')).map((n) => caches.delete(n)));
  } catch {
    // WebView sans service workers : rien à effacer.
  }
}
