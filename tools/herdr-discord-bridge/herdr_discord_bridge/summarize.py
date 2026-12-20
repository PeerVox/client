"""Résumé d'un tour d'agent via le modèle local (LiteLLM -> Qwen). Échec => None (repli par règles)."""
from __future__ import annotations

import logging
import re

import aiohttp

log = logging.getLogger("bridge.summary")
_USER_TURN = re.compile(r"^\s*[❯›>]\s+\S")
_THINK = re.compile(r"<think>[\s\S]*?</think>", re.I)
PROMPT = (
    "Tu résumes UN tour de travail d'un agent de code, en français, pour une notification Discord.\n"
    "Règles : 2 à 6 puces Markdown ('- '), 400 caractères maximum au total. Dis ce qui a été FAIT "
    "(actions, fichiers ou sujets clés), les résultats chiffrés utiles (tests, build) et, s'il y en a, "
    "ce qui reste à valider ou à décider. Ne recopie pas la sortie, ne cite pas de blocs de code, "
    "n'invente rien : si l'information manque, ne la mentionne pas. Réponds uniquement par les puces."
)


def last_turn(text: str) -> str:
    """Garde le dernier tour : à partir de la dernière demande utilisateur (ligne '❯ …') si présente."""
    lines = text.splitlines()
    for i in range(len(lines) - 1, -1, -1):
        if _USER_TURN.match(lines[i]):
            return "\n".join(lines[i:])
    return text


async def summarize(text: str, base: str, model: str, key: str | None, timeout: float = 45) -> str | None:
    if not (base and model and text.strip()):
        return None
    headers = {"Authorization": f"Bearer {key}"} if key else {}
    body = {"model": model, "temperature": 0.2, "max_tokens": 800,
            "chat_template_kwargs": {"enable_thinking": False},  # sans réflexion : 2x plus rapide, plus court
            "messages": [
        {"role": "system", "content": PROMPT}, {"role": "user", "content": text[-12000:]}]}
    try:
        async with aiohttp.ClientSession(headers=headers, timeout=aiohttp.ClientTimeout(total=timeout)) as http:
            async with http.post(f"{base.rstrip('/')}/chat/completions", json=body) as resp:
                if resp.status >= 400:
                    log.warning("Résumé LLM : HTTP %s", resp.status)
                    return None
                out = (await resp.json())["choices"][0]["message"].get("content") or ""
    except Exception as exc:
        log.warning("Résumé LLM indisponible : %s", type(exc).__name__)
        return None
    out = _THINK.sub("", out).strip()
    return out[:1500] or None
