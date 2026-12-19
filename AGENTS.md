# AGENTS — Règles permanentes d'orchestration (Backspace Client RS)

Source : instruction utilisateur du 2026-12-19. Ces règles s'appliquent à toute la durée du projet.

1. **Interdiction des `sleep` supérieurs à 10 secondes.**
2. **Privilégier les événements de fin de tâche Herdr** plutôt que le polling.
3. **Vérifier l'état réel des agents après chaque délégation** (`herdr agent get` / `herdr agent list`).
4. **Dès qu'un agent termine, intégrer son travail immédiatement et lui attribuer une nouvelle tâche.**
5. **Claude et Codex travaillent simultanément.**
6. **Pendant leur travail, OpenCode réalise ses propres tâches** : intégration, validation, suivi CI/CD.
7. **Ne jamais attendre inutilement lorsqu'une tâche est disponible.**
8. **Ne jamais boucler sur un blocage identique** : après deux échecs sur la même cause, changer d'approche ou escalader.

Détail complet : `ORCHESTRATION.md`.