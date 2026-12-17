# Tâches V1.0.0 — Orchestration Herdr

## État actuel (2026-12-18)

### Modifications intégrées (commit a44c441)
- Keyring natif (Codex) : ✅ TERMINÉ — windows-native, apple-native, Linux Unavailable sans DBus
- DM (Codex) : ✅ TERMINÉ — core/dm.rs, stores DM, événements WS DM
- UI complète (Claude) : ✅ TERMINÉ — connexion, espaces, salons, messages, DM, état Elm pur
- Tests : 438 PASS, clippy sans erreurs

### Agents disponibles
- backspace-clientrs-claude (w3:p3) : working — Voice LiveKit + Admin/Présence (PRIORITY 2)
- backspace-clientrs-codex (w3:p4) : working — Social + Search (PRIORITY 2)

### Tâches PRIORITY 2 déléguées (2026-12-18)

### Codex : Keyring natif (PRIORITY 1)
**Objectif** : Terminer l'implémentation du keyring natif et résoudre le blocage dbus.

**Actions** :
1. Vérifier l'implémentation actuelle dans crates/secrets/src/store.rs
2. Tester sur Windows (Credential Manager) et macOS (Keychain)
3. Pour Linux : soit installer libdbus-1-dev, soit utiliser une alternative sans DBus
4. Ajouter des tests d'intégration pour valider le keyring réel
5. Vérifier que l'authentification fonctionne avec le keyring

**Référence** : analysis/feature-parity.md section 1

### Claude : Interface graphique Iced (PRIORITY 1)
**Objectif** : Compléter l'interface graphique Iced pour la connexion et le chat.

**Actions** :
1. Vérifier l'état actuel de crates/ui/src/app.rs et state.rs
2. Implémenter l'écran de connexion (login/register)
3. Vérifier la navigation entre espaces et salons
4. Vérifier l'envoi/réception de messages
5. Intégrer avec bs-core et bs-transport

**Référence** : analysis/feature-parity.md sections 2-8

### Codex : DM et Invites (PRIORITY 2)
**Objectif** : Implémenter les DM complets et les invites.

**Actions** :
1. Vérifier les modules dm_call et invite dans bs-core
2. Implémenter les routes transport pour DM (GET/POST /api/dm, messages DM)
3. Implémenter les routes transport pour invites (POST /api/invites, GET /api/invites/code/:code)
4. Ajouter des tests d'intégration

**Référence** : analysis/feature-parity.md sections 3 et 8

### Claude : Search et Social (PRIORITY 2)
**Objectif** : Implémenter la recherche et les fonctionnalités sociales.

**Actions** :
1. Vérifier les modules search et social dans bs-core
2. Implémenter les routes transport pour search (GET /api/channels/:id/search, GET /api/dm/:id/search)
3. Implémenter les routes transport pour social (POST /api/social/requests, GET /api/social/friends, etc.)
4. Ajouter des tests d'intégration

**Référence** : analysis/feature-parity.md sections 10 et 11

### Codex : Voice LiveKit (PRIORITY 2)
**Objectif** : Implémenter les appels audio/vidéo LiveKit.

**Actions** :
1. Vérifier le module voice dans bs-core et media dans bs-media
2. Implémenter l'intégration SDK LiveKit 0.13
3. Ajouter voice_join/leave/state/status
4. Ajouter des tests de signalisation

**Référence** : analysis/feature-parity.md section 14

### Claude : Admin et Présence (PRIORITY 2)
**Objectif** : Implémenter l'administration et la présence.

**Actions** :
1. Vérifier les modules instances et presence dans bs-core
2. Implémenter les routes transport admin (GET /api/admin/instance, PATCH /api/admin/settings, etc.)
3. Implémenter la présence (statuts, broadcast, replica)
4. Ajouter des tests d'intégration

**Référence** : analysis/feature-parity.md sections 12 et 15

## Règles d'orchestration
- Maximum deux développeurs actifs simultanément (Claude et Codex)
- Délégation exclusive via Herdr (herdr agent prompt)
- Hermes coordonne uniquement
- Révues croisées : Claude revoie Codex, Codex revoie Claude
- Pas de relance d'audit sans modification réelle du code