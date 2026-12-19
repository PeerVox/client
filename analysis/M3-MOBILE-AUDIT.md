# M3 — Audit de préparation mobile du frontend (Android / iOS, Tauri 2)

Date : 19/12/2026 — périmètre : `frontend/` (aucune modification de `src-tauri/`).
Méthode : lecture statique du code + tests vitest (jsdom). **Aucun test sur appareil, émulateur ou WebView mobile réel** : tout ce qui touche au rendu réel (encoche, clavier, geste, notification) est marqué « non vérifié ».

## 0. Constat d'ensemble

- Le frontend upstream a déjà une couche mobile complète (`MobileShell`, pile d'écrans, `MobileBottomNav`, feuilles basses, `useVisualViewportInset`, `viewport-fit=cover`, `interactive-widget=resizes-content` dans `index.html:5`). Elle a été conçue pour navigateur/PWA, pas pour un shell Tauri mobile.
- **Le projet Tauri mobile n'existe pas** : pas de `src-tauri/gen/android` ni `gen/apple` (seul `gen/schemas` existe), aucune configuration mobile dans `tauri.conf.json`. Le point d'entrée `#[cfg_attr(mobile, tauri::mobile_entry_point)]` (`src-tauri/src/lib.rs:119`) et `crate-type` (`Cargo.toml:12`) sont prêts. Aucune cible mobile n'a donc jamais été compilée : tout écart ci-dessous est théorique tant qu'`tauri android init` / `ios init` n'a pas été exécuté (domaine Codex).
- Détection mobile : `isMobileViewport()` (`platform/interfaceScale.ts:20-24`, largeur < 600 px ou < 768 px logiques) pour le layout ; `isMobileOs()` (`platform/platform.ts:34`, UA) pour les contrôles de fenêtre. Cohérent pour des téléphones ; une tablette large (≥ 768 px logiques) obtient le layout desktop (comportement upstream, non vérifié en Tauri).

## 1. Écarts (fichier:ligne, priorité)

### P1 — bloquants probables pour une V mobile

| # | Écart | Preuve | Statut |
|---|-------|--------|--------|
| M3-1 | **Notifications mobiles absentes de fait.** (a) `requestNotificationPermission()` renvoie `true` sans rien demander dès `isElectron()` (donc sous Tauri) : `platform/notifications.ts:36`. Aucune demande de permission runtime n'existe dans le frontend (aucune importation de `@tauri-apps/plugin-notification`, absent de `package.json`) ; or Android 13+ exige une permission d'exécution pour les notifications (comportement de la plateforme Android, à confirmer sur appareil). (b) Le bridge n'implémente pas `onNotificationClick` (`platform/tauriBridge.ts`, aucune occurrence) : toucher une notification n'ouvre pas le salon (`NotificationController.tsx:24`). Vrai aussi sur desktop. (c) `showNotification` repose sur la commande Rust `send_notification` (`tauriBridge.ts:34-37`). (d) Web Push est inactif sous Tauri (`!isElectron()`, cf. analyse KriKrixs) et il n'y a pas de FCM/APNs : application en arrière-plan = WebSocket suspendu par l'OS = **aucune notification hors premier plan** (non vérifié sur appareil, mais attendu sur les deux OS). | grep + lecture | Non corrigé (demande Rust + décision d'architecture push) |
| M3-2 | **Zone sûre haute absente.** `--safe-top` n'est consommée que par `ui/Modal.tsx:56`. `MobileScreenHeader.tsx:15` (`h-12`), les en-têtes de `MobileChatScreen`, `MobileSpacesScreen`, `MobileDmsScreen`, `MobileYouScreen` n'ajoutent aucun `padding-top`. Avec `viewport-fit=cover` (`index.html:5`) le contenu peut passer sous l'encoche / la barre d'état. Rendu réel selon plateforme (iOS : oui avec `cover` ; Android : dépend du mode edge-to-edge de l'activité généré par Tauri) : **non vérifié**. | `grep safe-top src` | Non corrigé : correctif de layout non vérifiable par vitest (jsdom ne calcule pas `env()`) |
| M3-3 | **Cibles tactiles de 32 px** (`w-8 h-8`) pour les boutons d'en-tête / barre vocale : `MobileScreenHeader.tsx:19`, `MobileChatScreen.tsx:119,168`, `MobileYouScreen.tsx:92`, `MobileSpacesScreen.tsx:809,819`, `MobileVoiceFullScreen.tsx:280,311`, `MobileVoiceMiniBar.tsx:97,116,132`. Les repères usuels sont 44 pt (iOS HIG) / 48 dp (Material). Boutons `w-6 h-6` (24 px) : `MobileFolderSheet.tsx:63,69`, `MobileGroupDmInfo.tsx:452`, `MobileVoiceFullScreen.tsx:487`. `MobileBottomNav` : hauteur 56 px (`ToastContainer.tsx:17`) = OK. | grep | Non corrigé (changement visuel transversal, décision design) |

### P2 — à traiter avant diffusion

| # | Écart | Preuve |
|---|-------|--------|
| M3-4 | **iOS identifié comme `darwin`.** `tauriBridge.ts:17-22` : l'UA d'un iPhone contient « like Mac OS X » → `platform = 'darwin'` → `isElectronMac()` vrai (`platform.ts:5`) → chemins macOS desktop (`ScreenShareSetup.tsx:537`, `KeybindsPanel.tsx:38,167,352`, `systemAudioNote.ts:55`, `VideoSection.tsx:36`). Pas de valeur `ios` dans le type `platform` d'`electron.d.ts`. Android → `linux` (UA « Linux »). |
| M3-5 | **Retour système / geste.** `MobileShell.tsx:163-170` : balayage depuis le bord gauche (`useSwipeGesture.ts:12`, seuil 20 px) et `popstate` (`MobileShell.tsx:173-180`). Sur iOS, le geste de bord WKWebView peut entrer en concurrence (navigation arrière native) ; sur Android 13+ le geste « retour prédictif » et le bouton retour Android → comportement du WebView Tauri **non vérifié** (dépend de l'activité générée). Le test `navigationChain.test.ts` ne couvre que la logique. |
| M3-6 | **Fonctions desktop sans équivalent mobile exposées par le bridge** : `setBadgeCount` no-op (`tauriBridge.ts:39`), `onDeepLink` no-op (`tauriBridge.ts:57`) : pas de lien profond (`backspace://`/universal links) donc pas d'ouverture d'invitation depuis le navigateur/mail. `getAutoLaunchSettings`, raccourcis globaux, partage d'écran (`onScreenShareSources`) sont sans objet sur mobile ; vérifier que leurs panneaux sont masqués (non audité en détail). |
| M3-7 | **Médias / permissions** : micro/caméra (`getUserMedia`) exigent les déclarations de permission Android (`RECORD_AUDIO`, `CAMERA`) et les clés iOS (`NSMicrophoneUsageDescription`, `NSCameraUsageDescription`) dans les projets générés, inexistants à ce jour. Appels vocaux en arrière-plan (service de premier plan Android, audio en arrière-plan iOS) : non couverts. |

### P3 — confort

| # | Écart | Preuve |
|---|-------|--------|
| M3-8 | `InstancePicker` : texte FR/EN codé en dur (`InstancePicker.tsx:5-8`) au lieu de i18n (5 locales ailleurs). Acceptable pour une V1, à noter. |
| M3-9 | Zone sûre du bas : gérée (`globals.css:43`, `MobileSpacesScreen.tsx:930`, composeur `MessageInput.tsx:614`). Clavier virtuel : `useVisualViewportInset` + `MobileShell.tsx:190-200` + `MessageInput.tsx:564-700` (stratégie visualViewport/focusin). Conception solide mais **conçue pour iOS PWA/Safari** ; comportement dans WKWebView Tauri et WebView Android **non vérifié**. |

## 2. InstancePicker sur mobile — état après correctifs

Avant : `autoFocus` systématique (ouvre le clavier dès le lancement, masque titre et bouton), pas de `autoCapitalize`/`autoCorrect` (le clavier mobile pouvait mettre une majuscule initiale ou « corriger » l'URL), aucune zone sûre (`p-4` seul). `inputMode="url"` et cible bouton ≈ 44 px (`py-2.5` + 24 px de ligne) déjà corrects.

## 3. Correctifs appliqués (triviaux, vérifiés vitest)

`frontend/src/components/InstancePicker.tsx` :
- `autoCapitalize="none"` et `autoCorrect="off"` sur le champ URL ;
- `autoFocus` désactivé sur OS mobile (`isMobileOs()`) ;
- `padding-top/bottom: max(1rem, var(--safe-top|--safe-bottom))` sur le conteneur.

`frontend/src/components/InstancePicker.test.tsx` : 2 tests ajoutés (attributs + zones sûres ; pas de focus automatique sur UA Android). Limite : jsdom ne résout pas `env()` : on teste la présence des variables, pas le rendu.

Résultats : `tsc --noEmit` OK ; `vitest run src/components/InstancePicker.test.tsx src/platform` : 16 fichiers, 161 tests passés (2 todo). Suite complète non relancée après ce changement mineur (dernier état complet : 3408 tests verts avant ce correctif).

## 4. Non corrigé volontairement (et pourquoi)

- M3-2/M3-3 : changements de layout transversaux invérifiables sans rendu réel ; risque de régression sur la mise en page upstream.
- M3-1, M3-4, M3-6, M3-7 : dépendent de `src-tauri/` (Codex) ou du projet mobile généré.

## 5. Recommandations d'ordre

1. Codex : `tauri android init` / `ios init`, activer `tauri-plugin-notification` en mobile, déclarer les permissions (M3-1, M3-7).
2. Décider du modèle de notification en arrière-plan (FCM/APNs ou aucune) — décision produit/architecture, humaine.
3. Test sur émulateur Android puis appareil iOS : encoche (M3-2), clavier (M3-9), gestes (M3-5), puis agrandir les cibles tactiles (M3-3) en une passe unique.
4. Ajouter une valeur `ios`/`android` au type `platform` du bridge (M3-4) une fois les cibles compilées.

Vérifiez les références de code avant de vous y appuyer.
