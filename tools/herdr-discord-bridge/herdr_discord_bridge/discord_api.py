"""Client Discord minimal (REST + Gateway v10) basé sur aiohttp. Le token n'est jamais journalisé."""
from __future__ import annotations

import asyncio
import json
import logging
import random

import aiohttp

API = "https://discord.com/api/v10"
INTENTS_FULL = (1 << 0) | (1 << 9) | (1 << 15)  # GUILDS | GUILD_MESSAGES | MESSAGE_CONTENT
INTENTS_NO_CONTENT = (1 << 0) | (1 << 9)
log = logging.getLogger("bridge.discord")


class DiscordError(RuntimeError):
    pass


class Discord:
    def __init__(self, token: str, channel_id: str, owner_id: str):
        self._token, self.channel_id, self.owner_id = token, channel_id, owner_id
        self._http: aiohttp.ClientSession | None = None
        self.bot_id: str | None = None

    async def _session(self) -> aiohttp.ClientSession:
        if self._http is None or self._http.closed:
            self._http = aiohttp.ClientSession(headers={
                "Authorization": f"Bot {self._token}",
                "User-Agent": "DiscordBot (herdr-discord-bridge, 1.0)"})
        return self._http

    async def close(self) -> None:
        if self._http and not self._http.closed:
            await self._http.close()

    async def _req(self, method: str, path: str, body: dict | None = None, auth: bool = True):
        http = await self._session()
        for _ in range(3):
            async with http.request(method, API + path, json=body) as resp:
                if resp.status == 429:
                    await asyncio.sleep(min(float((await resp.json()).get("retry_after", 1)), 10))
                    continue
                if resp.status >= 400:
                    raise DiscordError(f"{method} {path.split('?')[0]} -> HTTP {resp.status}")
                return await resp.json() if resp.content_type == "application/json" else None
        raise DiscordError(f"{method} {path.split('?')[0]} -> limité par Discord")

    async def me(self) -> dict:
        return await self._req("GET", "/users/@me")

    async def channel(self) -> dict:
        return await self._req("GET", f"/channels/{self.channel_id}")

    def _mentions(self, mention: bool) -> dict:
        return {"parse": [], "users": [self.owner_id]} if mention else {"parse": []}

    async def post(self, content: str = "", *, embeds=None, components=None, mention: bool = False) -> str:
        if mention:
            content = f"<@{self.owner_id}> {content}"
        body = {"content": content, "allowed_mentions": self._mentions(mention)}
        if embeds:
            body["embeds"] = embeds
        if components:
            body["components"] = components
        return (await self._req("POST", f"/channels/{self.channel_id}/messages", body))["id"]

    async def edit(self, message_id: str, **fields) -> None:
        fields["allowed_mentions"] = self._mentions(False)
        await self._req("PATCH", f"/channels/{self.channel_id}/messages/{message_id}", fields)

    async def react(self, message_id: str, emoji: str) -> None:
        from urllib.parse import quote
        await self._req("PUT", f"/channels/{self.channel_id}/messages/{message_id}/reactions/{quote(emoji)}/@me")

    async def respond(self, interaction: dict, kind: int, data: dict) -> None:
        data = {**data, "allowed_mentions": self._mentions(False)}
        await self._req("POST", f"/interactions/{interaction['id']}/{interaction['token']}/callback",
                        {"type": kind, "data": data})

    async def gateway(self, on_event) -> None:
        """Boucle de connexion Gateway avec reprise; ne retourne jamais (annulable)."""
        intents, session_id, resume_url, seq, backoff = INTENTS_FULL, None, None, None, 1
        while True:
            try:
                url = resume_url or (await self._req("GET", "/gateway/bot"))["url"]
                http = await self._session()
                async with http.ws_connect(f"{url}?v=10&encoding=json", heartbeat=None, max_msg_size=0) as ws:
                    hello = await ws.receive_json()
                    interval = hello["d"]["heartbeat_interval"] / 1000
                    hb = asyncio.create_task(self._heartbeat(ws, interval, lambda: seq))
                    try:
                        if session_id and seq is not None:
                            await ws.send_json({"op": 6, "d": {"token": self._token, "session_id": session_id, "seq": seq}})
                        else:
                            await ws.send_json({"op": 2, "d": {
                                "token": self._token, "intents": intents,
                                "properties": {"os": "linux", "browser": "herdr-bridge", "device": "herdr-bridge"}}})
                        backoff = 1
                        async for msg in ws:
                            if msg.type != aiohttp.WSMsgType.TEXT:
                                break
                            p = json.loads(msg.data)
                            if p.get("s") is not None:
                                seq = p["s"]
                            op = p["op"]
                            if op == 0:
                                if p["t"] == "READY":
                                    session_id, resume_url = p["d"]["session_id"], p["d"]["resume_gateway_url"]
                                    self.bot_id = p["d"]["user"]["id"]
                                    log.info("Gateway prête")
                                else:
                                    asyncio.create_task(self._safe(on_event, p["t"], p["d"]))
                            elif op == 7:
                                break
                            elif op == 9:
                                session_id = resume_url = seq = None
                                break
                    finally:
                        hb.cancel()
                    if ws.close_code == 4014 and intents == INTENTS_FULL:
                        log.error("Intent MESSAGE_CONTENT non activé dans le portail développeur : "
                                  "repli sans contenu (boutons OK, réponses texte limitées aux mentions)")
                        intents = INTENTS_NO_CONTENT
                    elif ws.close_code in (4004, 4010, 4011, 4012, 4013):
                        raise DiscordError(f"Gateway refusée (code {ws.close_code})")
                    elif ws.close_code in (4007, 4009):
                        session_id = resume_url = seq = None
            except asyncio.CancelledError:
                raise
            except DiscordError:
                raise
            except Exception as exc:  # réseau, JSON, etc.
                log.warning("Gateway interrompue : %s", type(exc).__name__)
            await asyncio.sleep(backoff + random.random())
            backoff = min(backoff * 2, 30)

    @staticmethod
    async def _heartbeat(ws, interval: float, get_seq) -> None:
        await asyncio.sleep(interval * random.random())
        while True:
            await ws.send_json({"op": 1, "d": get_seq()})
            await asyncio.sleep(interval)

    @staticmethod
    async def _safe(handler, kind: str, data: dict) -> None:
        try:
            await handler(kind, data)
        except Exception as exc:
            log.error("Erreur traitement %s : %s", kind, type(exc).__name__)
