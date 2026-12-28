#!/usr/bin/env python3
"""LiveKit local jetable : clé aléatoire, config.json (jetons 6 h) pour le banc."""
import base64, hashlib, hmac, json, os, secrets, socket, sys, time
from pathlib import Path

probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
probe.connect(("192.0.2.1", 9))
ip = probe.getsockname()[0]
probe.close()
key, secret = "bench", secrets.token_hex(32)


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def token(identity, room="bench"):
    head = b64(json.dumps({"alg": "HS256", "typ": "JWT"}).encode())
    now = int(time.time())
    body = b64(json.dumps({
        "iss": key, "sub": identity, "nbf": now - 10, "exp": now + 21600,
        "video": {"roomJoin": True, "room": room, "canPublish": True, "canSubscribe": True},
    }).encode())
    sig = b64(hmac.new(secret.encode(), f"{head}.{body}".encode(), hashlib.sha256).digest())
    return f"{head}.{body}.{sig}"


here = Path(__file__).parent
(here / "config.json").write_text(json.dumps({
    "url": f"ws://{ip}:7880", "publisher": token("pub"), "subscriber": token("sub"),
    "others": [token("pub2"), token("pub3")],
    "rooms": [{"publisher": token("pub", f"bench{n}"), "subscriber": token("sub", f"bench{n}")} for n in range(8)]}))
os.environ["LIVEKIT_KEYS"] = f"{key}: {secret}"
binary = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/.local/opt/livekit/livekit-server")
os.execv(binary, [binary, "--bind", "0.0.0.0", "--node-ip", ip])
