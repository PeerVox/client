# M1 — Packaging Windows x64

- CLI Tauri : `npx --yes @tauri-apps/cli@2`, version 2.13.1.
- `frontend/dist` était présent avant le packaging. L'exécutable contient les ressources Tauri (recherche de `index.html` et CSP dans le PE). Le bundle CLI n'a pas relancé `beforeBuildCommand`.
- Bundle NSIS/MSI : deux essais ont échoué avec `cannot find binary path`. Le premier essai a averti que MSI était ignoré sur l'hôte Linux et a tenté NSIS; le second, NSIS seul avec `--no-binary-patching`, a échoué de la même façon.
- Repli ZIP créé et vérifié : `src-tauri/target/windows-dist/Backspace-Windows-x64.zip`, avec `backspace-tauri.exe` et `README.txt`. `unzip -t` : aucune erreur. Le README indique l'exigence WebView2, les étapes d'extraction/lancement et l'absence de signature.
- SHA-256 ZIP : `f97785e969785546107c66652f46a81d3fd2be85d15109ac024111fbd32dc294`.
- Le chemin du binaire source est resté inchangé. La première tentative Tauri l'a patché en place avant l'échec; un relink a rétabli un PE x64 valide. Hash actuel du `.exe` : `829498c4d972c4f6daa88bb819efd750f316671fc3dc20e2987d53f38afe53e0` (différent du hash référencé avant packaging).
- Pas d'exécution sur Windows/Wine; le runtime WebView2 et l'usage réel restent à valider.

VERDICT: COMPLETE (archive ZIP de repli créée et vérifiée; installateur NSIS/MSI indisponible par cross-bundle Linux)
