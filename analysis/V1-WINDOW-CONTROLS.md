# V1 — Correctif prioritaire : gestion des fenêtres (CRITÈRE BLOQUANT)

> Instruction utilisateur du 2026-12-18. La RC11 ne dispose d'aucun contrôle de
> fenêtre. Défaut bloquant pour la V1.0.0 : aucune RC ne doit être distribuée
> tant que ce correctif n'est pas intégré **et** validé réellement.
> Cible d'intégration : **RC12** (prochaine release candidate).
> Interdiction formelle : ne pas réintroduire Electron pour gérer les fenêtres.

## 1. Constat vérifié (état RC11)

- `src-tauri/tauri.conf.json` : fenêtre `main` avec `"decorations": false` →
  aucune barre de titre native, donc aucun contrôle de fenêtre sur aucune plateforme.
- Aucun composant frontend ne rend de contrôles de fenêtre. Le bridge expose
  `minimize`/`maximize`/`close` (`frontend/src/platform/tauriBridge.ts:28-30`)
  mais rien ne les appelle.
- Côté Rust, seules `window_minimize`, `window_toggle_maximize`, `window_close`
  existent (`src-tauri/src/lib.rs:41-59`, permissions `native-shell-commands`).
- Manquent : plein écran, déplacement/redimensionnement sans décorations,
  mémorisation taille/position, comportement multi-écrans, conventions natives
  par OS (macOS traffic lights notamment).

Conséquence : la fenêtre ne peut ni être fermée, réduite, maximisée, déplacée ni
redimensionnée par l'utilisateur. Défaut bloquant.

## 2. Fonctionnalités obligatoires (toutes bloquantes pour V1)

| # | Fonctionnalité |
|---|---|
| F1 | Fermer la fenêtre |
| F2 | Réduire la fenêtre |
| F3 | Maximiser et restaurer la fenêtre |
| F4 | Déplacer la fenêtre depuis la barre de titre |
| F5 | Redimensionner la fenêtre |
| F6 | Double-clic sur la barre de titre → maximiser/restaurer |
| F7 | Gestion du plein écran |
| F8 | Mémorisation de la taille et de la position |
| F9 | Comportement correct sur plusieurs écrans |

## 3. Compatibilité obligatoire

- Windows x64 et ARM64.
- Linux AMD64 et ARM64.
- macOS Intel et Apple Silicon.
- Conventions natives respectées par système :
  - **Windows** : barre de titre custom, contrôles à droite (réduire/maximiser/fermer),
    drag region = barre de titre, double-clic = maximiser/restaurer.
  - **Linux** : barre de titre custom, contrôles à droite (convention GNOME/KDE).
  - **macOS** : conventions Apple — traffic lights à gauche. Recommandation :
    conserver les décorations natives sur macOS (`decorations` activé uniquement
    sur macOS via `cfg` dans le setup Rust) plutôt que d'émuler.
- **Mobile (Android/iOS)** : aucun contrôle de fenêtre desktop. Navigation adaptée
  au fonctionnement natif Android/iOS (shell mobile existant, safe areas, gestes).
- Le frontend desktop et le frontend mobile doivent coexister sans régression.

## 4. Répartition

| Tâche | Responsable | Périmètre |
|---|---|---|
| WIN-1 | Claude | Interface : composant TitleBar desktop (boutons F1-F3, drag F4, double-clic F6), ergonomie, placement par OS, masquage mobile, tests frontend. |
| WIN-2 | Codex | Natif Tauri : commandes fullscreen/redimensionnement/déplacement, mémorisation taille+position (F8), multi-écrans (F9), décorations par OS (macOS natif), permissions minimales, vérification comportement multiplateforme. |
| WIN-3 | OpenCode | Intégration, gate RC12, validation réelle par plateforme, inscription aux critères bloquants V1. |

## 5. Directives techniques

- **Drag (F4)** : attribut `data-tauri-drag-region` sur la barre de titre — aucun
  permission IPC nécessaire (géré par la runtime Tauri).
- **Redimensionnement sans décorations (F5)** : fenêtres non décorées non
  redimensionnables nativement. Approche minimale : commandes Rust étroites
  (`window_set_size`, `window_set_position`) ou permissions `core:window`
  restreintes à la fenêtre `main`. Le choix de Codex doit respecter le principe
  de permissions minimales (pas de `core:window:default` global).
- **Plein écran (F7)** : commande `window_fullscreen` (toggle) + raccourci clavier.
- **Mémorisation (F8)** : persistance taille/position dans le répertoire config
  app (même pattern que `instance_url`) ou plugin `tauri-plugin-window-state` ;
  au démarrage, restaurer et **borner à la zone du moniteur** (F9).
- **Multi-écrans (F9)** : lors de la restauration, clamp position/taille dans les
  limites du moniteur courant ; tester déplacement entre écrans de tailles
  différentes.
- **Permissions** : chaque nouvelle commande ajoutée à `native-shell-commands`
  (ou permission dédiée) ; capability `default.json` mise à jour ; aucune permission
  générique accordée.
- **macOS** : `decorations` activé uniquement sur macOS (runtime `cfg`), traffic
  lights natifs ; barre de titre custom uniquement Windows/Linux.

## 6. Validation exigée (bloquante — preuve réelle obligatoire)

Aucune validation déclarative : chaque plateforme doit être testée réellement,
ou marquée **NON VALIDÉE** honnêtement. Règle ORCHESTRATION : les tests Linux ne
valident pas les comportements natifs Windows/macOS/mobile.

| Plateforme | Méthode de validation | Statut actuel |
|---|---|---|
| Windows x64 | Exécuter l'artefact RC sur machine réelle (F1-F9) | NON VALIDÉ |
| Windows ARM64 | Machine/arm64 ou émulation (F1-F9) | NON VALIDÉ |
| Linux AMD64 | WebView réelle sous Xvfb (WebKitGTK), F1-F9 | NON VALIDÉ |
| Linux ARM64 | Machine réelle ou émulation | NON VALIDÉ |
| macOS Intel / Apple Silicon | Runner macOS ou machine réelle ; traffic lights natifs | NON VALIDÉ |
| Android / iOS | Appareils réels ; navigation native, pas de contrôles desktop | NON VALIDÉ (phase M3) |

Preuves attendues pour WIN-3 : captures/constats d'exécution réelle par
plateforme disponible, journal des tests F1-F9, et statut honnête des
plateformes non testables depuis cette VM.

## 7. Critères d'acceptation WIN (DoD)

- F1-F9 fonctionnels sur desktop (Windows, Linux, macOS) avec conventions natives.
- Mobile : aucun contrôle desktop, navigation native conforme.
- Permissions Tauri minimales (capability mise à jour, aucune permission générique).
- Tests frontend TitleBar + tests Rust des nouvelles commandes ; `cargo test`,
  `cargo clippy -D warnings`, `cargo fmt --check`, `pnpm test`, `pnpm typecheck` verts.
- Intégré dans la RC12 ; gate OPEN pour toute RC suivante tant que la validation
  réelle n'est pas produite.
- Pas d'Electron.

VERDICT: PENDING — spécification établie ; WIN-1 (Claude) et WIN-2 (Codex) délégués ; validation réelle requise avant RC12.