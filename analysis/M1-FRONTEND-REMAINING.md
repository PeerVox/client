# M1 — corrections frontend restantes (réf. 80b6d92)

## Corrigé
1. **Partage d'écran sous Tauri** : `ScreenShareSetup` traitait Tauri comme Electron (`window.backspace` présent) et attendait une liste de sources jamais envoyée → flux « ancien desktop » bloqué. Désormais `isElectron() && !isTauriShell()` : sélecteur natif de la WebView via `getDisplayMedia()`, comme un navigateur. Test : `ScreenShareSetup.tauri.test.tsx` (échoue sans le correctif).
2. **Panneau Mises à jour** : le bridge ne fournissait pas `getUpdateStatus` ; bouton « Rechercher » inopérant. Capacité `external` annoncée (version affichée, aucun bouton mort) jusqu'à l'updater Rust (M3).
3. **« Changer d'instance »** : `clearInstanceUrl` n'avait aucun effet visible. Efface côté Rust puis recharge → le sélecteur réapparaît.

## Vérifié sans bug frontend
DM, présence, invitations, social, admin : stores/API upstream inchangés, couverts par la suite (3389 tests) et le smoke test (`smoke.flows.test.ts`) ; aucune dépendance Electron restante hors celles listées ci-dessous.

## Restes (hors périmètre frontend ou non vérifiables ici)
- Démarrage auto (`getAutoLaunchSettings`) : no-op, les bascules reviennent à « off » → commande Rust + plugin autostart.
- Badge non-lus (`setBadgeCount`), deep links (`onDeepLink`), clic sur notification : no-op → Rust.
- Raccourcis globaux / push-to-talk (`syncKeybinds` → false) : le PTT ne fonctionne que fenêtre au premier plan.
- Activité (jeu en cours) : `getCurrentActivity` → null.
- CSP : `frame-src https:`, `connect-src blob: data:` (voir M1-MEDIA-FIXES.md).
- Rendu réel WebView2/WebKitGTK, appels LiveKit, temps réel WS : non testés ici (jsdom uniquement) ; à valider sur machine.
