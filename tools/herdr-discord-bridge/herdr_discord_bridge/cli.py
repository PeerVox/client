from __future__ import annotations

import argparse
import asyncio
import fcntl
import logging
import sys

from . import config
from .bridge import Bridge
from .discord_api import Discord, DiscordError
from .herdr import Herdr
from .store import Store


class _Mask(logging.Filter):
    def __init__(self, secrets):
        super().__init__()
        self.secrets = [s for s in secrets if s]

    def filter(self, record):
        msg = record.getMessage()
        for s in self.secrets:
            msg = msg.replace(s, "[REDACTED]")
        record.msg, record.args = msg, ()
        return True


async def _check(s, discord: Discord) -> int:
    try:
        me = await discord.me()
        ch = await discord.channel()
    except DiscordError as exc:
        print(f"ÉCHEC Discord : {exc}")
        return 1
    finally:
        await discord.close()
    print(f"OK bot={me.get('username')} salon=#{ch.get('name')} propriétaire={s.owner_id} lien Ovis={'oui' if s.link_base else 'non'}")
    return 0


async def _run(s) -> None:
    discord, store = Discord(s.token, s.channel_id, s.owner_id), Store(s.db_path)
    bridge = Bridge(s, Herdr(s.herdr_bin), discord, store)
    gateway = asyncio.create_task(discord.gateway(bridge.on_event))
    logging.getLogger("bridge").info("Bridge démarré (poll %.1fs)", s.poll_seconds)
    try:
        while True:
            if gateway.done():
                gateway.result()
            try:
                await bridge.tick()
            except Exception as exc:
                logging.getLogger("bridge").warning("Relevé Herdr en échec : %s", type(exc).__name__)
            await asyncio.sleep(s.poll_seconds)
    finally:
        gateway.cancel()
        await discord.close()


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="herdr-discord-bridge")
    ap.add_argument("command", choices=["run", "check", "post-test"])
    cmd = ap.parse_args(argv).command
    s = config.load()
    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s %(message)s")
    for h in logging.getLogger().handlers:
        h.addFilter(_Mask(s.secrets))
    if cmd == "check":
        return asyncio.run(_check(s, Discord(s.token, s.channel_id, s.owner_id)))
    if cmd == "post-test":
        async def go():
            d = Discord(s.token, s.channel_id, s.owner_id)
            try:
                await d.post("🔧 Test du bridge Herdr↔Discord (aucune action requise).")
                print("Message de test envoyé")
            finally:
                await d.close()
        asyncio.run(go())
        return 0
    s.db_path.parent.mkdir(parents=True, exist_ok=True)
    lock = open(s.db_path.parent / "bridge.lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print("Un autre bridge tourne déjà", file=sys.stderr)
        return 1
    try:
        asyncio.run(_run(s))
    except DiscordError as exc:
        logging.getLogger("bridge").error("Arrêt : %s", exc)
        return 78  # configuration invalide : pas de redémarrage en boucle
    return 0
