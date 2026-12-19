# Correctifs i18n du vocal et de l'écran de choix d'instance

Date : 19/12/2026. Périmètre : `frontend/` uniquement (`src-tauri/` et `.gitea/` non touchés).

## 1. Couverture du toast d'échec vocal

Source serveur : `packages/server/src/routes/livekit.ts` (upstream c3290e3c) et `utils/auth.ts`.

| Code / statut | Origine | Texte dans les 5 locales (en, de, pt, ru, zh) |
|---|---|---|
| `voice_disabled` (503) | clés LiveKit absentes | présent |
| `voice_connect_forbidden` (403) | permission CONNECT | présent |
| `channel_not_found` (404) | salon inconnu | présent |
| `not_dm_member` (403) | appel DM | présent |
| `validation_failed` (400) | corps invalide | présent |
| `unauthorized` (401) | **vrai code du 401 de cette route** (`authenticate`, `utils/auth.ts:105`) | présent |
| `account_deleted` (401) | compte supprimé (`utils/auth.ts:81`) | présent |
| `invalid_credentials` | **ne concerne pas cette route** : c'est le code de `POST /api/auth/login` | présent (vérifié quand même) |
| `voice:status.connectionFailed` (titre du toast) | client | présent ×5 |

Constat : **aucun texte manquant** ; rien à corriger côté locales. Précision sur l'énoncé de la tâche : la route `/api/livekit/token` ne renvoie pas `invalid_credentials` ; son 401 est `unauthorized` (ou `account_deleted`). Un 401 sur une route authentifiée déclenche `onUnauthorized` (`api/client.ts:492`) : l'échec de jeton avec session expirée **déconnecte la session**, comportement upstream attendu, pas un défaut du vocal.

Limites : (a) `describeError` traduit les erreurs HTTP à code connu ; un code inconnu retombe sur le message du serveur (anglais) ; (b) à l'étape « connexion LiveKit », le toast montre le message brut du SDK (anglais, non localisable, texte exact non observé) ; (c) les textes de, pt, ru, zh existaient déjà ; leur qualité n'est pas relue ici.

Test ajouté : `src/i18n/voiceErrors.test.ts` (10 tests) : pour chaque locale, les 8 codes et `connectionFailed` sont non vides ; `describeError(new HttpError(…, code))` renvoie exactement le texte de la locale (jamais le message brut du serveur).

## 2. M3-8 — i18n de `InstancePicker`

- Les textes FR/EN codés en dur (`InstancePicker.tsx:5-8`, détection via `navigator.language`) sont remplacés par `useTranslation('desktop')`, clés `instancePicker.{title,hint,continue,invalid,insecure}` ajoutées aux 5 `locales/*/desktop.json` (7 lignes chacun, rien d'autre modifié).
- Le catalogue est chargé avant le premier rendu (`main.tsx` : `initI18n()` attendu avant `render`), donc l'écran s'affiche dans la langue choisie sans clignotement.
- **Régression de comportement à connaître** : le français n'est pas une des 5 locales ; un utilisateur dont le navigateur est en français voyait l'écran en français, il le verra désormais en **anglais** (repli). Ajouter le français est un chantier de langue complet (hors périmètre).
- Les traductions de/pt/ru/zh sont de moi, **non relues par un locuteur natif** : à valider avant diffusion.
- Test : `InstancePicker.test.tsx` +5 (un par locale : titre, bouton, message d'erreur identiques au catalogue, clés non vides).

## 3. Vérifications

- `tsc --noEmit` : OK.
- Tests ciblés : `src/i18n` + `InstancePicker.test.tsx` : 11 fichiers, 122 tests passés ; `voiceErrors.test.ts` seul : 10 tests passés.
- Suite complète : 338 fichiers, 3430 tests passés, 1 todo (`connect-src ws:`), 126 s. Elle a démarré avant l'ajout de `unauthorized`/`account_deleted` à `voiceErrors.test.ts` ; ce fichier a été relancé seul après (10 tests passés).

Vérifiez les références de code avant de vous y appuyer.
