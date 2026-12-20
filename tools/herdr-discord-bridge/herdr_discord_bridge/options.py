"""Détection des choix proposés par un agent bloqué (boutons Discord)."""
from __future__ import annotations

import re

_NUM = re.compile(r"^\s*(?:[❯›>▶»]\s*)?(\d{1,2})[.)]\s+(\S.{0,200})$")
_YN = re.compile(r"\((?:y/n|Y/n|y/N)\)|\[(?:y/n|Y/n|y/N)\]")


def parse_options(text: str) -> list[dict]:
    """Retourne [{label, keys}] (au plus 5). Seul le dernier bloc numéroté est retenu."""
    tail = text.splitlines()[-30:]
    runs: list[list[tuple[str, str]]] = []
    cur: list[tuple[str, str]] = []
    for line in tail:
        m = _NUM.match(line)
        if m:
            cur.append((m.group(1), m.group(2).strip()))
        elif line.strip() and cur:
            runs.append(cur)
            cur = []
    if cur:
        runs.append(cur)
    if runs and 2 <= len(runs[-1]) <= 5 and runs[-1][0][0] == "1":
        return [{"label": f"{n}. {lbl}"[:80], "keys": [n]} for n, lbl in runs[-1]]
    if _YN.search("\n".join(tail[-5:])):
        return [{"label": "Oui", "keys": ["y", "enter"]}, {"label": "Non", "keys": ["n", "enter"]}]
    return []
