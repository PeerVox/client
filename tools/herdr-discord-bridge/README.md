# Bridge Herdr/Ovis ↔ Discord

Réutilise `backspace_supervisor` (`run_command`, `redact`). Herdr 0.9.5 via CLI, Discord via aiohttp (REST + Gateway v10), sans nouvelle dépendance.

- Relevé des agents toutes les 2 s (`agent list`, `state_change_seq`); `blocked` confirmé sur 2 relevés.
- `blocked` : question complète (découpée, secrets masqués), mention du propriétaire, boutons si choix numérotés ou (y/n), lien `{link_base}/?pane=<id>&view=chat`.
- `working`→`done/idle` : résumé en embed, sans mention; résumés rapprochés fusionnés par édition; contenu identique ignoré.
- Réponse Discord à un message du bridge → `agent prompt` (ou `pane send-text` + Entrée si l'agent est bloqué). Refus si : auteur ≠ propriétaire, préfixe `!`, pane sans agent, question périmée.
- Persistance : `~/.local/state/herdr-discord-bridge/state.sqlite3`.

Secrets : `~/.config/backspace-bridge/secrets.env` (0600) : `DISCORD_BOT_TOKEN`, `DISCORD_CHANNEL_ID`, `DISCORD_OWNER_ID`. Intent « Message Content » à activer.

```sh
cd tools/herdr-discord-bridge
PYTHONPATH=.:../backspace-supervisor python3 -m unittest discover -s tests -t .
PYTHONPATH=.:../backspace-supervisor python3 -m herdr_discord_bridge check      # valide token/salon
PYTHONPATH=.:../backspace-supervisor python3 -m herdr_discord_bridge post-test  # message de test
systemctl --user enable --now herdr-discord-bridge
```
Le webhook d'alertes Ovis (`~/.config/ovis/alert-webhook.json`) n'est pas modifié : à retirer seulement après validation.
