"""Accès à Herdr 0.9.5 via la CLI (socket API). Jamais de shell, arguments en liste."""
from __future__ import annotations

import json

from backspace_supervisor.integrations import IntegrationError, run_command


class Herdr:
    def __init__(self, binary: str):
        self.bin = binary

    async def _json(self, *args: str, timeout: float = 20):
        res = await run_command([self.bin, *args], timeout=timeout)
        if res.returncode:
            raise IntegrationError("herdr", "failed", res.stderr or res.stdout[:200] or "Commande Herdr en échec")
        try:
            data = json.loads(res.stdout)
        except json.JSONDecodeError as exc:
            raise IntegrationError("herdr", "invalid_response", "Réponse Herdr illisible") from exc
        return data.get("result", data) if isinstance(data, dict) else data

    async def agents(self) -> list[dict]:
        return (await self._json("agent", "list")).get("agents", [])

    async def agent(self, target: str) -> dict:
        data = await self._json("agent", "get", target)
        return data.get("agent", data)

    async def read(self, target: str, lines: int = 80) -> str:
        res = await run_command(
            [self.bin, "agent", "read", target, "--source", "recent-unwrapped", "--lines", str(lines)], timeout=15)
        if res.returncode:
            raise IntegrationError("herdr", "read_failed", res.stderr or "Lecture Herdr en échec")
        return res.stdout

    async def prompt(self, target: str, text: str) -> None:
        await self._json("agent", "prompt", target, text)

    async def send_text(self, pane_id: str, text: str) -> None:
        await self._json("pane", "send-text", pane_id, text)

    async def send_keys(self, target: str, *keys: str) -> None:
        await self._json("agent", "send-keys", target, *keys)
