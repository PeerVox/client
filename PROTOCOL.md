# PROTOCOL — Contrats réseau client↔serveur

> ⏳ **En attente de consolidation Phase 1.** Source de vérité : `analysis/protocol-api.md` (inventaire exhaustif REST + WebSocket + auth + rôles + uploads + fédération). Ce document ne sera rempli qu'avec des contrats **vérifiés** contre la source upstream (`c3290e3c…`), avec références fichier:ligne. Aucune invention de comportement protocole.

## Ce qui sera documenté

- Routes API REST (méthode, chemin, auth, rôles, types requête/réponse).
- Événements WebSocket (noms exacts, payloads, direction, canaux).
- Authentification (flux, tokens, refresh, 2FA/MFA, stockage).
- Rôles et permissions.
- Uploads (mécanisme, limites, types).
- Fédération (protocole, endpoints, découverte).
- Schémas des entités (User, Space, Channel, Message, DM, Friend…).

## Règle

Chaque contrat doit être traçable vers un fichier de la source upstream. Ambiguïtés marquées `AMBIGU` jusqu'à vérification.