#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
test_env="${HOME:?HOME doit être défini}/.config/backspace-clientrs/test.env"

if [[ ! -r "$test_env" ]]; then
  echo "Configuration illisible ou absente : ~/.config/backspace-clientrs/test.env" >&2
  exit 2
fi

cd "$repo_root"
echo "Lancement du test réel contre l'instance Backspace de test (aucun identifiant affiché)."
cargo test -p backspace-app --test real_instance -- --ignored --nocapture
