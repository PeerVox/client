from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path

HOME = Path.home()
SECRETS = HOME / ".config/backspace-bridge/secrets.env"


def _read_env(path: Path) -> dict[str, str]:
    env: dict[str, str] = {}
    if path.exists():
        for line in path.read_text().splitlines():
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, v = line.split("=", 1)
                env[k.strip()] = v.strip().strip("\"'")
    return env


@dataclass(frozen=True)
class Settings:
    token: str
    channel_id: str
    owner_id: str
    link_base: str | None
    herdr_bin: str = str(HOME / ".local/bin/herdr")
    db_path: Path = HOME / ".local/state/herdr-discord-bridge/state.sqlite3"
    poll_seconds: float = 2.0
    min_summary_interval: float = 30.0
    llm_base: str | None = "https://litellm.thelasky.fr/v1"
    llm_model: str | None = "qwen4-35b-a3b"
    llm_key: str | None = None

    @property
    def secrets(self) -> tuple[str, ...]:
        return tuple(x for x in (self.token, self.llm_key) if x)


def load() -> Settings:
    env = {**_read_env(SECRETS), **{k: v for k, v in os.environ.items() if k.startswith(("DISCORD_", "OVIS_LINK"))}}
    missing = [k for k in ("DISCORD_BOT_TOKEN", "DISCORD_CHANNEL_ID", "DISCORD_OWNER_ID") if not env.get(k)]
    if missing:
        raise SystemExit(f"Variables manquantes : {', '.join(missing)} (voir {SECRETS})")
    for k in ("DISCORD_CHANNEL_ID", "DISCORD_OWNER_ID"):
        if not env[k].isdigit():
            raise SystemExit(f"{k} doit être numérique")
    link = env.get("OVIS_LINK_BASE")
    if not link:  # champ non secret du webhook Ovis existant
        try:
            link = json.loads((HOME / ".config/ovis/alert-webhook.json").read_text()).get("link_base")
        except (OSError, ValueError):
            link = None
    key = None
    try:  # clé LiteLLM lue depuis son fichier dédié, jamais affichée
        key = (HOME / ".config/ai-agents/litellm.key").read_text().strip() or None
    except OSError:
        pass
    return Settings(env["DISCORD_BOT_TOKEN"], env["DISCORD_CHANNEL_ID"], env["DISCORD_OWNER_ID"], link,
                    llm_key=key, **({"llm_base": None} if env.get("BRIDGE_NO_LLM") else {}))
