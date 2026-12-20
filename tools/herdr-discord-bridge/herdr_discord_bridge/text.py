"""Nettoyage, masquage des secrets et découpage des textes envoyés à Discord."""
from __future__ import annotations

import hashlib
import re

from backspace_supervisor.security import redact as _base_redact

_ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07")
_BOX = re.compile(r"^[\s─│┌┐└┘├┤┬┴┼╭╮╰╯═║╔╗╚╝▌▐█▀▄·•▔▁]*$")
_EXTRA = (
    re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)"),
    re.compile(r"\b[MNO][A-Za-z0-9_-]{23,}\.[A-Za-z0-9_-]{6}\.[A-Za-z0-9_-]{27,}\b"),
    re.compile(r"\b(?:sk|pk|rk)-[A-Za-z0-9_-]{20,}\b"),
    re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b"),
    re.compile(r"\bAKIA[0-9A-Z]{16}\b"),
    re.compile(r"(?i)\b(token|passwd|passphrase|authorization|client[_-]?secret)\s*[:=]\s*\S+"),
    re.compile(r"(?<=://)[^/\s:@]+:[^/\s@]+(?=@)"),
)


def redact(value: str, known: tuple[str, ...] = ()) -> str:
    for secret in known:
        if len(secret) >= 8:
            value = value.replace(secret, "[REDACTED]")
    value = _base_redact(value)
    for pattern in _EXTRA:
        value = pattern.sub("[REDACTED]", value)
    return value


def clean(text: str, known: tuple[str, ...] = ()) -> str:
    """Retire ANSI, cadres de TUI et lignes vides répétées, puis masque les secrets."""
    lines, blank = [], 0
    for line in redact(_ANSI.sub("", text), known).splitlines():
        line = line.rstrip()
        if _BOX.match(line):
            blank += 1
            if blank > 1 or not lines:
                continue
            line = ""
        else:
            blank = 0
        lines.append(line)
    return "\n".join(lines).strip()


def fingerprint(*parts: str) -> str:
    return hashlib.sha256("\x00".join(parts).encode()).hexdigest()[:16]


def chunks(text: str, size: int = 1900, max_chunks: int = 6) -> tuple[list[str], bool]:
    """Découpe par lignes; si trop long, conserve la fin (là où se trouve la question)."""
    out, cur = [], ""
    for line in text.replace("```", "ʼʼʼ").splitlines() or [""]:
        while len(line) > size:
            if cur:
                out.append(cur)
                cur = ""
            out.append(line[:size])
            line = line[size:]
        if len(cur) + len(line) + 1 > size:
            out.append(cur)
            cur = line
        else:
            cur = f"{cur}\n{line}" if cur else line
    if cur:
        out.append(cur)
    truncated = len(out) > max_chunks
    return out[-max_chunks:], truncated


_FOOTER = re.compile(
    r"^\s*(?:[❯›>]\s*)?$|shift\+tab|/clear to save|esc to interrupt|bypass permissions|^\s*[⏵▶»]+"
    r"|^\s*\S\s+\S+ (?:for|pendant) \d.*(?:done|terminé)")


def strip_footer(text: str) -> str:
    """Retire le pied de page des TUI d'agents (invite vide, mode auto, durée de tour)."""
    lines = text.splitlines()
    while lines and _FOOTER.search(lines[-1]):
        lines.pop()
    return "\n".join(lines).strip()
