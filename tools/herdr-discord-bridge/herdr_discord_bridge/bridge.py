"""Logique du bridge : états Herdr -> Discord, réponses Discord -> agents."""
from __future__ import annotations

import asyncio
import logging
import time
from urllib.parse import urlencode

from .options import parse_options
from .store import Store
from .summarize import last_turn, summarize
from .text import chunks, clean, fingerprint, strip_footer, to_markdown

log = logging.getLogger("bridge")
STATUS_FLAGS = 64  # message éphémère
CONFIRM_TICKS = 2  # un état 'blocked' doit être observé sur 2 relevés consécutifs (anti-scintillement)


def agent_label(a: dict) -> str:
    return a.get("name") or a.get("terminal_title_stripped") or f"{a.get('agent')} {a['pane_id']}"


def last_response(text: str, max_lines: int = 30, max_chars: int = 3500) -> str:
    """Fin de la sortie de l'agent, en Markdown, coupée sur une limite de ligne."""
    body = to_markdown("\n".join(text.splitlines()[-max_lines:]))
    if len(body) > max_chars:
        body = "…\n" + body[-max_chars:].split("\n", 1)[-1]
    return body


def buttons(opts: list[dict]) -> list[dict]:
    """Une rangée de choix (<=5) + une rangée avec le bouton de réponse libre (modale)."""
    rows = []
    if opts:
        rows.append({"type": 1, "components": [
            {"type": 2, "style": 1, "label": o["label"], "custom_id": f"a:{n}"} for n, o in enumerate(opts)]})
    rows.append({"type": 1, "components": [{"type": 2, "style": 2, "label": "✍️ Répondre…", "custom_id": "m"}]})
    return rows


def validate_reply(text: str) -> str | None:
    """Retourne un motif de refus, sinon None. Le texte ne va jamais à un shell, seulement à un agent."""
    if text.lstrip().startswith("!"):
        return "Les commandes shell (préfixe `!`) sont interdites depuis Discord."
    if len(text) > 4000:
        return "Message trop long (4000 caractères max)."
    if any(ord(c) < 32 and c not in "\n\t" for c in text):
        return "Caractères de contrôle interdits."
    return None


class Bridge:
    def __init__(self, settings, herdr, discord, store: Store, clock=time.time):
        self.s, self.herdr, self.discord, self.store, self.now = settings, herdr, discord, store, clock
        self._seen_blocked: dict[str, tuple[int, int]] = {}
        self._tasks: set[asyncio.Task] = set()
        self._summarizing: set[str] = set()

    def _spawn(self, coro) -> None:
        task = asyncio.ensure_future(coro)
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)

    async def drain(self) -> None:
        while self._tasks:
            await asyncio.gather(*list(self._tasks), return_exceptions=True)

    # ---------- Herdr -> Discord ----------
    def link(self, a: dict) -> str | None:
        if not self.s.link_base:
            return None
        return f"{self.s.link_base.rstrip('/')}/?{urlencode({'pane': a['pane_id'], 'view': 'chat'})}"

    def _link_md(self, a: dict) -> str:
        url = self.link(a)
        return f"[Ouvrir dans Ovis]({url})" if url else f"pane `{a['pane_id']}`"

    async def _read(self, pane_id: str, lines: int) -> str:
        return clean(await self.herdr.read(pane_id, lines), self.s.secrets)

    async def tick(self) -> None:
        for a in await self.herdr.agents():
            if not a.get("agent"):
                continue
            pid, st, seq = a["pane_id"], a.get("agent_status"), a.get("state_change_seq", 0)
            p = self.store.pane(pid)
            prev = p["status"] if p else None
            if st != prev:
                self.store.update_pane(pid, status=st)
            try:
                if st == "blocked":
                    last_seq, n = self._seen_blocked.get(pid, (None, 0))
                    n = n + 1 if last_seq == seq else 1
                    self._seen_blocked[pid] = (seq, n)
                    if n >= CONFIRM_TICKS and not (p and p["q_seq"] == seq and p["open_q"]):
                        await self.notify_question(a, seq)
                else:
                    self._seen_blocked.pop(pid, None)
                    if p and p["open_q"]:
                        await self.resolve_question(pid)
                    if st in ("done", "idle") and prev == "working" and pid not in self._summarizing:
                        self._summarizing.add(pid)  # le résumé LLM ne bloque pas la détection des questions
                        self._spawn(self._notify_done_safe(a))
            except Exception as exc:
                log.error("Notification %s : %s", pid, type(exc).__name__)

    async def notify_question(self, a: dict, seq: int) -> None:
        pid, now = a["pane_id"], self.now()
        text = await self._read(pid, 80)
        fp = fingerprint("\n".join(text.splitlines()[-25:]))
        p = self.store.pane(pid) or {}
        if p.get("q_fp") == fp and now - (p.get("q_at") or 0) < 600:
            self.store.update_pane(pid, q_seq=seq)  # même question déjà notifiée : pas de doublon
            return
        opts = parse_options(text)
        parts, truncated = chunks(text)
        head = f"⚠️ **{agent_label(a)}** attend une réponse — {self._link_md(a)}\n" \
               "↩️ Répondez à ce message (ou à l'un des suivants)" + (" ou utilisez les boutons." if opts else ".")
        if truncated:
            head += "\n_(question longue : début omis, voir le lien)_"
        head_id = await self.discord.post(head, mention=True)
        self.store.add_message(head_id, pid, "question", fp)
        last = head_id
        for i, part in enumerate(parts):
            comps = buttons(opts) if i == len(parts) - 1 else None
            last = await self.discord.post(f"```\n{part}\n```", components=comps)
            self.store.add_message(last, pid, "question", fp, opts if comps else None)
        self.store.update_pane(pid, q_seq=seq, q_fp=fp, q_at=now, open_q=last)

    async def resolve_question(self, pane_id: str) -> None:
        p = self.store.pane(pane_id)
        if p and p["open_q"]:
            try:
                await self.discord.edit(p["open_q"], components=[])
            except Exception as exc:
                log.warning("Retrait boutons impossible : %s", type(exc).__name__)
            self.store.update_pane(pane_id, open_q=None)

    async def _notify_done_safe(self, a: dict) -> None:
        try:
            await self.notify_done(a)
        except Exception as exc:
            log.error("Résumé %s : %s", a["pane_id"], type(exc).__name__)
        finally:
            self._summarizing.discard(a["pane_id"])

    async def notify_done(self, a: dict) -> None:
        pid, now = a["pane_id"], self.now()
        turn = last_turn(strip_footer(await self._read(pid, 200)))
        fp = fingerprint(pid, turn)
        p = self.store.pane(pid) or {}
        if p.get("summary_fp") == fp:
            return
        body = await summarize(turn, self.s.llm_base, self.s.llm_model, self.s.llm_key) \
            or last_response(turn, max_lines=8, max_chars=800)  # repli par règles si le modèle est indisponible
        embed = {"title": f"✅ {agent_label(a)[:200]}", "color": 0x2ECC71,
                 "description": body or "_(aucune sortie lisible)_",
                 "footer": {"text": f"{a.get('agent')} · {pid}"}}
        if self.link(a):
            embed["url"] = self.link(a)
        if p.get("summary_msg") and now - (p.get("summary_at") or 0) < self.s.min_summary_interval:
            await self.discord.edit(p["summary_msg"], embeds=[embed])  # coalescence : pas de nouvelle notification
            mid = p["summary_msg"]
        else:
            mid = await self.discord.post("", embeds=[embed], components=buttons([]))
        self.store.add_message(mid, pid, "summary", fp)
        self.store.update_pane(pid, summary_msg=mid, summary_at=now, summary_fp=fp)

    # ---------- Discord -> Herdr ----------
    async def _current_fp(self, pane_id: str) -> str:
        text = await self._read(pane_id, 80)
        return fingerprint("\n".join(text.splitlines()[-25:]))

    async def on_event(self, kind: str, d: dict) -> None:
        if kind == "MESSAGE_CREATE":
            await self.on_message(d)
        elif kind == "INTERACTION_CREATE" and d.get("type") == 3:
            await self.on_interaction(d)
        elif kind == "INTERACTION_CREATE" and d.get("type") == 5:
            await self.on_modal(d)

    async def on_message(self, m: dict) -> None:
        author = m.get("author", {})
        if author.get("bot") or author.get("id") != self.s.owner_id or m.get("channel_id") != self.s.channel_id:
            return
        ref = (m.get("message_reference") or {}).get("message_id")
        text = (m.get("content") or "").strip()
        if not ref or not text:
            return
        entry = self.store.message(ref)
        if not entry:
            await self.discord.react(m["id"], "❓")
            return
        reason = validate_reply(text)
        if not reason:
            reason = await self._deliver(entry, text)
        if reason:
            await self.discord.react(m["id"], "❌")
            await self.discord.post(f"❌ {reason}")
        else:
            await self.discord.react(m["id"], "✅")

    async def _deliver(self, entry: dict, text: str) -> str | None:
        pid = entry["pane_id"]
        try:
            a = await self.herdr.agent(pid)
        except Exception:
            return f"Agent introuvable (pane `{pid}`) : la session a pris fin."
        if not a.get("agent"):
            return "Ce pane ne contient plus d'agent reconnu : aucun envoi."
        if a.get("agent_status") == "blocked":
            if entry["kind"] == "question" and entry["fp"] != await self._current_fp(pid):
                return "La question a changé depuis ce message : répondez au message le plus récent."
            await self.herdr.send_text(pid, " ".join(text.split()))
            await self.herdr.send_keys(pid, "enter")
        else:
            await self.herdr.prompt(pid, text)
        return None

    async def on_interaction(self, i: dict) -> None:
        uid = ((i.get("member") or {}).get("user") or i.get("user") or {}).get("id")
        if uid != self.s.owner_id:
            await self.discord.respond(i, 4, {"content": "⛔ Pilotage réservé au propriétaire.", "flags": STATUS_FLAGS})
            return
        entry = self.store.message(i["message"]["id"])
        if i["data"].get("custom_id") == "m":
            if not entry:
                await self.discord.respond(i, 4, {"content": "Message inconnu ou expiré.", "flags": STATUS_FLAGS})
                return
            await self.discord.respond(i, 9, {
                "custom_id": f"r:{i['message']['id']}", "title": "Répondre à l'agent"[:45],
                "components": [{"type": 1, "components": [{
                    "type": 4, "custom_id": "text", "style": 2, "label": "Votre réponse",
                    "required": True, "max_length": 4000}]}]})
            return
        try:
            idx = int(i["data"]["custom_id"].split(":", 1)[1])
            option = entry["options"][idx]
        except (TypeError, ValueError, IndexError, KeyError):
            await self.discord.respond(i, 4, {"content": "Bouton inconnu ou expiré.", "flags": STATUS_FLAGS})
            return
        pid = entry["pane_id"]
        try:
            a = await self.herdr.agent(pid)
            if a.get("agent_status") != "blocked" or entry["fp"] != await self._current_fp(pid):
                raise LookupError
        except Exception:
            await self.discord.respond(i, 4, {"content": "La question n'est plus d'actualité (répondue ou modifiée).",
                                              "flags": STATUS_FLAGS})
            await self.resolve_question(pid)
            return
        await self.herdr.send_keys(pid, *option["keys"])
        base = i["message"].get("content", "")
        await self.discord.respond(i, 7, {"content": f"{base}\n✅ Choix envoyé : **{option['label']}**", "components": []})
        self.store.update_pane(pid, open_q=None)

    async def on_modal(self, i: dict) -> None:
        uid = ((i.get("member") or {}).get("user") or i.get("user") or {}).get("id")
        if uid != self.s.owner_id:
            await self.discord.respond(i, 4, {"content": "⛔ Pilotage réservé au propriétaire.", "flags": STATUS_FLAGS})
            return
        cid = i["data"].get("custom_id", "")
        entry = self.store.message(cid.split(":", 1)[1]) if cid.startswith("r:") else None
        text = ""
        for row in i["data"].get("components", []):
            for c in row.get("components", []):
                if c.get("custom_id") == "text":
                    text = (c.get("value") or "").strip()
        reason = "Message inconnu ou expiré." if not entry else (
            "Réponse vide." if not text else validate_reply(text) or await self._deliver(entry, text))
        if reason:
            await self.discord.respond(i, 4, {"content": f"❌ {reason}", "flags": STATUS_FLAGS})
            return
        await self.discord.respond(i, 4, {"content": "✅ Réponse envoyée à l'agent.", "flags": STATUS_FLAGS})
        if entry["kind"] == "question":
            await self.resolve_question(entry["pane_id"])
