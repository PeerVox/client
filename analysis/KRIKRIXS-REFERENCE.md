# Correspondance versions Backspace Client RS ↔ upstream

## Référence upstream définitive (2026-12-19, instruction utilisateur)

- **Projet** : https://github.com/KriKrixs/backspace (fork) — remplace définitivement TheZwiss/backspace comme référence fonctionnelle.
- **Dernière release stable** : `v1.13.0`, commit `07afa6c83568de0460e4f9b30f4717e26bb58668` (2026-12-18 16:03 +0100), message « chore: release 1.13.0 ».
- Clone local de référence (lecture seule) : `/tmp/krikrixs/repo`.
- **Ancienne référence** : TheZwiss/backspace `v1.12.0`, commit `c3290e3c8c1077dbaefc71d215113406096eaafe` (clone `/home/ai/projects/backspace-upstream`) — remplacée.
- Tags de release du fork : v1.13.0-rc.2 (`6705136e`) → v1.13.0-rc.7 (`7242a12c`) → v1.13.0 (`07afa6c8`). Pas de tag v1.13.0-rc.1 ou v1.12.x poussés sur le fork.

## Numérotation locale (règle temporaire, 2026-12-19)

La numérotation locale **v1.0.0-rc.N** est conservée temporairement ; chaque RC documente la version KriKrixs sous-jacente.

| RC locale | Commit upstream KriKrixs | Version KriKrixs | Notes |
|---|---|---|---|
| v1.0.0-rc.13 | c3290e3c (TheZwiss) | 1.12.0 | Tag poussé, pipeline échoué (sccache), pas de release publiée |
| v1.0.0-rc.14 | c3290e3c (TheZwiss) | 1.12.0 | Release publiée, EXE x64 vérifié (SHA-256 `d90b75f0…1fc5c0`, PE32+ x86-64) |
| v1.0.0-rc.15+ | 07afa6c8 (KriKrixs) | 1.13.0 | Synchronisation frontend en cours (Claude), alignement backend à venir (Codex) |

**Règle** : ne jamais réutiliser un tag existant ; la prochaine RC disponible est v1.0.0-rc.15.

## Périmètre de la migration

- Conserver : Tauri 2, Rust, frontend React embarqué, nos correctifs (instanceRouting, bridge platform, i18n, CSP, mobile, fenêtres, vocal toast).
- Ne pas porter : Electron, serveur, fichiers fork-specific (electron-builder, release URLs fork, CI fork).
- Ne pas modifier le serveur ; vérifier seulement les évolutions REST/WS/LiveKit entre c3290e3c et 07afa6c8 (divergences de contrat signalées à Codex).

VERDICT: COMPLETE — référence KriKrixs v1.13.0 (07afa6c8) établie et documentée ; synchronisation déléguée.