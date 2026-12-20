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
> **Progression 2026-12-20** : F4 pause caméra/partage (`4df590b1`) et F1 AFK (`886ab03a`+suite)
> portés et validés (`cefb981a` : tsc 0, vitest 3609+1todo, build 0) ; F2 épinglés (`f203cdb1`)
> porté et validé (`43e77c09` : tsc 0, vitest 3627+1todo, build 0). F3 statut profil en cours.
> Audio réel caméra/partage/micro et pinning réel contre serveur `supportsPins` : à valider en
> RÉEL (Win/macOS/Linux), pas testables ici.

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