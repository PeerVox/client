# FEATURE_PARITY — Matrice de parité fonctionnelle

> État d'implémentation réel par domaine : `docs/RELEASE_CHECKLIST.md`. ⏳ **Matrice détaillée en attente de consolidation Phase 1.** Source : `analysis/feature-parity.md` (synthèse des 31 docs `docs/systems/` + décisions + analyse du code). Cette matrice relie chaque fonctionnalité à ses fichiers sources, contrats réseau et dépendances, et fixe la priorité V1.

> **Note 2026-12-20** : parité synchronisée sur TOUTES les branches nommées du fork KriKrixs
> (fetch `--prune` 2026-12-20). Inventaire 32 branches + décisions + paquets F1-F12/R1 :
> `analysis/KRIKRIXS-BRANCHES-ROADMAP.md`. Client référence `main`=`07afa6c8` (v1.13.0,
> intégré par `5d84922a`) ; travail `dev`=`671f50e5`. 127 fichiers web de `main..dev` déjà
> présents dans notre frontend, **40 absents** (liste exacte dans le doc). Paquets P1 client :
> AFK, épinglés, statut profil, pause caméra/partage, silence canal-affiché, photos
> verticales, confirmation join vocal, « You: » DM, présence vocale survol, spectateurs
> partage, changement d'instance login, bulles DM statut. Reportés : webhooks (dépendent
> serveur non déployé). Hors périmètre justifié : test S3, dep `ws` serveur, CI fork, strip
> EXIF (serveur). Obsolètes/doublons justifiés dans le doc. Aucune feature déclarée terminée
> sans preuve vérifiable et reliage à la source `dev`.
> **Progression 2026-12-20** : paquets P1 portés et validés — F4 pause+F1 AFK (`cefb981a`,
> tsc 0/vitest 3609+1todo/build 0), F2 épinglés (`43e77c09`, 3627+1todo), F3 statut profil
> (`e3951a6c`, 3638+1todo, statut via authStore.updateProfile chemin WS JS), F5 silence
> canal-affiché (`b7ca62b4`, 3648+1todo), F7 confirmation join vocal (`b0f29f53`, 3684+1todo,
> VoiceJoinConfirmDialog/useVoiceChannelClick + voiceJoinConfirmEnabled/ClickDelayMs),
> F8 « You: » DM (`b1dcc823`, 3692+1todo, dmFormatters complété), F12 bulles DM statut
> (`ea763a92`, 3696+1todo, pastille STATUS_DOT_CLASS 1à1), F11 changement d'instance login
> (`c9a56f61`, 3701+1todo, drapeau CHANGE_INSTANCE_FLAG + InstancePicker prérempli/Annuler +
> lien LoginPage, test nouveau 71 lignes). R1 rendu (aucune commande Tauri requise), R2
> enrichissement SessionSnapshot fait (`023402fb`, supportsPins/voiceUserStates/isAfk
> top-level). Restants : F6 photos verticales, F9 présence vocale survol, F10 spectateurs
> partage (pas de contrat Rust dédié — vérification en cours). Audio réel caméra/partage/micro, pinning réel contre serveur
> `supportsPins`, statuts/participation vocaux, fullscreen : à valider en RÉEL (Win/macOS/Linux),
> pas testables ici.

## Colonnes prévues

| Fonctionnalité | Système source | Contrats réseau | Priorité V1 | Notes |
|---|---|---|---|---|

## Périmètre

- **Client à implémenter** : tout ce que le client fait (UI, protocole, médias, natives).
- **Serveur** : NE PAS réécrire (priorité absolue : le client).
- **Hors périmètre** : à justifier.

Aucune fonctionnalité ne sera déclarée « terminée » sans preuve vérifiable et sans reliage à la source.

## État actuel (V1.0.0-FIXES-5)

**Parité fonctionnelle : NON COMPLÈTE**

Fonctionnalités manquantes dans l'interface :
- DM (conversations privées)
- Groupes (DM groupe)
- Appels (voix/vidéo LiveKit)
- Social (amis, demandes, découverte, mutuals)
- Invitations (génération, join par code, public join, join request)
- Présence (statuts, replica presence, broadcast)
- Admin (settings, users, invites CRUD, peering approvals)
- Notifications (cues audio, notification policy, DND gate)

**Blocages corrigés :**
- Backend keyring OS : ✅ CORRIGÉ — `Unavailable` au lieu de map mémoire (V1.0.0-FIXES-5)
- Test `overwrite` isolé : ✅ CORRIGÉ — mock isolé par test (V1.0.0-FIXES-5)

**Prochaines étapes :**
1. Compléter la parité fonctionnelle P0/P1 (DM, groupes, appels, social, invitations, présence, admin, notifications)
2. Vérifier les tests d'intégration transport/protocol
3. Exécuter cargo-audit
4. Vérifier les binaires multiplateforme (Win/macOS/Linux) via cargo-dist
5. Valider la V1.0.0