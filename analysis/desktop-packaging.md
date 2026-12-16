# Client desktop Electron — packaging, distribution, signature, mises à jour

Source analysée : https://github.com/TheZwiss/backspace @ commit `c3290e3c8c1077dbaefc71d215113406096eaafe`
Portée : `packages/desktop/electron-builder.yml`, `scripts/afterPack.js`, `scripts/macSign.js`, `electronbuild.sh`, `io.github.TheZwiss.backspace.yml`, `signatures/cla.json`, `docs/systems/desktop.md` (§build), `docs/systems/desktop-security.md`, `.github/workflows/release.yml` (référencé).

## 1. Configuration de build (electron-builder.yml)

- `appId: com.backspace.desktop`, `productName: Backspace`.
- `artifactName: "${productName}-${version}-${os}-${arch}.${ext}"` — nommage groupé par plateforme dans la liste GitHub assets.
- `directories.output: dist-electron` ; `files: dist/**/*`, `resources/**/*` ; exclusions `uiohook-napi/build/**` (sinon crash : node-gyp-build préfère build/ aux prebuilds/).
- `asarUnpack: **/*.node` (modules natifs décompressés de l'asar).
- `npmRebuild: false` (binaires uiohook-napi prébuildés).
- `afterPack: ./scripts/afterPack.js` (nettoyage natif → fuses → signature macOS ad-hoc, dans cet ordre).
- `publish: provider github, owner TheZwiss, repo backspace`.
- `protocols: backspace://` (deep links).
- `mac`: category social-networking, minSystemVersion 12.0, `NSAudioCaptureUsageDescription`, **target: dmg uniquement** (zip retiré — 250 MB morts par release car update macOS impossible en ad-hoc ; le zip revient avec Developer ID).
- `win`: icon, target (NSIS par défaut).

## 2. Pipeline afterPack (scripts/afterPack.js, macSign.js)

Ordre dans le hook unique `afterPack` :
1. **Nettoyage modules natifs** host-compiled (build/, build.bak/, bin/ de uiohook-napi).
2. **Flip des fuses Electron** via `@electron/fuses` `flipFuses()` (RunAsNode off, EnableNodeCliInspectArguments off, OnlyLoadAppFromAsar on) — PAS via la clé `electronFuses:` d'electron-builder 26, car le flip builder s'exécute APRÈS afterPack et AVANT signature — il réécrirait le binaire déjà scellé par macOS, invalidant le seal. Chargé via `await import()` (compat CommonJS/ESM).
3. **Signature macOS ad-hoc** (`macSign.js`, en dernier) : `codesign --force --sign - --timestamp=none` — d'abord chaque `.node`/`.dylib` sous Contents/Resources (--deep n'y atteint pas), puis `--deep` sur tout le `.app`, puis `codesign --verify --deep --strict`. Nécessaire car le packaging invalide les signatures ad-hoc des binaires Electron prébuildés (rename exe, réécriture Info.plist, injection app.asar, suppression fichiers) → sans re-seal, macOS dit « Backspace.app is damaged ». `hasRealSigningIdentity()` (CSC_LINK || CSC_NAME) désactive ce fallback si une vraie identité est configurée.

## 3. Distribution par plateforme

| Plateforme | Artefacts | Signature | Notes |
|---|---|---|---|
| macOS | `.dmg` (arm64 + x64) | **ad-hoc** (macSign.js) | min 12.0 ; NSAudioCaptureUsageDescription ; pas de notarization ; Gatekeeper prompt au 1er lancement |
| Windows | `.exe` (NSIS) | **unsigned** | SmartScreen prompt |
| Linux | `.AppImage` (x86_64), `.deb` | **unsigned** | pas de repo apt GPG |

- `CSC_IDENTITY_AUTO_DISCOVERY: "false"` dans release.yml pour toutes plateformes (arrête la recherche d'identité dans le keychain du runner — ≠ ne pas signer).
- Release : 4 runners, 6 artefacts (mac arm64/x64, win x64, linux x86_64 AppImage + deb).

## 4. Flatpak (io.github.TheZwiss.backspace.yml)

- `app-id: io.github.TheZwiss.backspace`, base `org.electronjs.Electron2.BaseApp` 25.08, runtime `org.freedesktop.Platform` 25.08, sdk + extension `node24`.
- `finish-args` : `--share=ipc`, `--share=network`, `--socket=wayland`, `--socket=fallback-x11`, `--socket=pulseaudio`, `--device=all`, `--talk-name=org.kde.StatusNotifierWatcher`, `--talk-name=org.freedesktop.Notifications`, `--system-talk-name=org.freedesktop.UPower`, `--env=XCURSOR_PATH=...`.
- Screen capture médiée par les **desktop portals** (pas de socket direct).
- Module `backspace` : buildsystem simple, append-path node24, debuginfo désactivé (binaires Electron déjà stripés).

## 5. Script de build local (electronbuild.sh)

- `pnpm build:all` (mac/win/linux × arm64/x64) → copie des artefacts vers `packages/desktop/installers/` (dmg, exe, AppImage, deb, zip). Erreur si 0 artefact.

## 6. Mises à jour (electron-updater)

- Provider GitHub (`publish` block), check 10 s après launch puis /4 h.
- **macOS : auto-update IMPOSSIBLE en ad-hoc** — Squirrel.Mac valide contre le designated requirement (cdhash) du bundle running ; un cdhash ad-hoc change à chaque build → aucune release future ne match. `updateCapability.ts` le mesure à runtime (`codesign -d -r-` → `manual`/`auto`) ; en `manual` : autoDownload OFF, pas de Restart. Flip auto vers `auto` dès qu'un Developer ID atterrit.
- **Windows : update sans vérification de signature** (app unsigned, pas de publisher à valider) → un release/token compromis pourrait livrer une update malveillante (HTTPS protège le transport, pas l'intégrité de la release).
- **Linux : pas de vérification** (AppImage/deb unsigned).
- Gap known : sans Developer ID/Authenticode, l'auto-update est soit impossible (mac) soit non vérifiée (win/linux).

## 7. Signature / notarization — gaps et étapes d'acquisition (desktop-security.md)

- **macOS Developer ID + notarization** : pas fait. Étapes : membership Apple Developer (~99 $/an) → certificat Developer ID Application (.p12) → secrets GitHub (MACOS_CERTIFICATE, MACOS_CERTIFICATE_PWD) → App Store Connect API key (APPLE_API_KEY, _ID, _ISSUER) → release.yml macOS : CSC_LINK/CSC_KEY_PASSWORD + mac.notarize/afterSign → vérifier `codesign --verify --deep --strict`, `spctl -a -vv`, `xcrun notarytool history`.
- **Windows code-signing** : pas fait. OV (~300-500 $/an, SmartScreen ramp-up) ou EV (~300-600 $/an, trust immédiat, HSM/cloud signing type Azure Trusted Signing/SignPath car un token USB ne se branche pas sur un runner GitHub).
- **Linux** : pas de certificat requis pour AppImage/deb ; confiance = repo GPG si repo apt (non détaillé, priorité basse).
- **Asar integrity fuse** : NON activé (gap gated sur Developer ID) — sans signature forgeable-resistant, la protection est limitée (un attaquant qui modifie app.asar peut recomputer le hash Info.plist).

## 8. CLA (signatures/cla.json)

- Fichier de contributeurs signés (format CLA Assistant : name, id, comment_id, created_at, repoId, pullRequestNo). 1 contributeur listé. Non pertinent pour le client Rust (gouvernance amont).

## 9. Implications pour le client Rust (Phase 2/3)

- **Packaging Rust** : remplacer electron-builder par un pipeline natif (cargo + bundlers : macOS `.app`/`.dmg` via `cargo-bundle`/`create-dmg`, Windows `.msi`/NSIS via `cargo-wix`/NSIS, Linux `.AppImage`/`.deb` via `cargo-deb`/`appimage-builder`). Tauri a son propre bundler si option Tauri retenue.
- **Signature** : reprendre le même modèle (Developer ID mac, Authenticode win) — le gap amont est documenté, le client Rust doit au minimum reproduire le capability probe (updateCapability) ou améliorer (signature dès le départ).
- **Fuses Electron** : non applicables ; équivalent = durcissement binaire (pas de node embed, strip, pas de REPL).
- **Flatpak** : possible de conserver un manifest Flatpak pour le client Rust (base freedesktop, portals pour screen capture).
- **Deep links** : registre OS `backspace://` à reproduire (single-instance + protocol handler).

**AMBIGU** : le choix du bundler Rust dépend du framework graphique retenu (Phase 2) — Tauri bundler vs cargo-bundle vs Iced/egui + bundlers manuels.

VERDICT: COMPLETE