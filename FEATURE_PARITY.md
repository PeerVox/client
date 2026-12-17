# FEATURE_PARITY — Matrice de parité fonctionnelle

> État d'implémentation réel par domaine : `docs/RELEASE_CHECKLIST.md`. ⏳ **Matrice détaillée en attente de consolidation Phase 1.** Source : `analysis/feature-parity.md` (synthèse des 31 docs `docs/systems/` + décisions + analyse du code). Cette matrice relie chaque fonctionnalité à ses fichiers sources, contrats réseau et dépendances, et fixe la priorité V1.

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