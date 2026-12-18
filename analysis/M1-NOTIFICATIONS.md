# M2 — Notifications natives Tauri

État initial : plugin Tauri notification absent; bridge frontend laissé intact.

## Implémentation

- `tauri-plugin-notification = 2.3.3` intégré dans `src-tauri/Cargo.toml`; le paquet annonce `rust-version = 1.77.2`, compatible avec le MSRV 1.85 du shell.
- Plugin enregistré dans le builder Tauri.
- Commande IPC `send_notification` (title/body), validation des champs et erreur générique; aucune donnée de notification n'est journalisée.
- Groupe de permissions Tauri dédié `notification-commands`, limité à `send_notification`; les commandes JavaScript du plugin ne sont pas directement accordées au renderer.
- Le canal WS existant `backspace://session-event` reste la source d'événements; aucun événement serveur artificiel n'est ajouté.

## Contrat frontend

Commande `send_notification` : `{ title: string, body: string }`, résultat `void`; invocation Tauri en camelCase.

Exemple pour le bridge (à intégrer côté frontend) :

```ts
import { invoke } from '@tauri-apps/api/core';

export function showNativeNotification(title: string, body: string): Promise<void> {
  return invoke('send_notification', { title, body });
}
```

Le bridge peut écouter `backspace://session-event` (enveloppe `{ origin, event }`), sélectionner `event.type === 'message_create'` selon ses règles de notification, puis appeler cette commande avec un titre et un aperçu expurgé du message. Le backend ne décide pas de la politique de notification.

## Validation Windows

`cargo xwin build --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --release` : succès après sélection du vrai `lld-link` LLVM. Le binaire est un PE32+ GUI x86-64. `cargo tree -i tauri-plugin-notification --target x86_64-pc-windows-msvc` confirme l'intégration; `cargo tree -i gtk-sys --target x86_64-pc-windows-msvc` ne retourne aucune dépendance GTK. `cargo fmt --check` et les métadonnées Cargo passent. Avertissements LLD uniquement sur les fichiers PDB absents du CRT.

La documentation Tauri précise que les notifications Windows sont prises en charge pour les applications installées; le test de compilation croisée ne valide pas leur affichage runtime. [Référence Tauri](https://v2.tauri.app/plugin/notification/).

VERDICT: COMPLETE (plugin intégré, contrat livré, build Windows x64 validé)
