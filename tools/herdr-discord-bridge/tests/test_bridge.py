import asyncio
import unittest

from herdr_discord_bridge.bridge import Bridge, validate_reply
from herdr_discord_bridge.config import Settings
from herdr_discord_bridge.options import parse_options
from herdr_discord_bridge.store import Store
from herdr_discord_bridge.text import chunks, clean, strip_footer, to_markdown

TOKEN = "MTIzNDU2Nzg5MDEyMzQ1Njc4OTA.AbCdEf.abcdefghijklmnopqrstuvwxyz1"
OWNER, CHAN = "111", "222"
DIALOG = "Voulez-vous lancer rm ?\n ❯ 1. Oui\n   2. Oui, toujours\n   3. Non\n"


class FakeHerdr:
    def __init__(self):
        self.agents_list, self.text, self.calls = [], DIALOG, []

    async def agents(self): return self.agents_list
    async def agent(self, t):
        for a in self.agents_list:
            if a["pane_id"] == t: return a
        raise RuntimeError("introuvable")
    async def read(self, t, n=80): return self.text
    async def prompt(self, t, x): self.calls.append(("prompt", t, x))
    async def send_text(self, t, x): self.calls.append(("text", t, x))
    async def send_keys(self, t, *k): self.calls.append(("keys", t, k))


class FakeDiscord:
    def __init__(self): self.posts, self.edits, self.reacts, self.responds, self.n = [], [], [], [], 0
    async def post(self, content="", *, embeds=None, components=None, mention=False):
        self.n += 1
        self.posts.append(dict(id=str(self.n), content=content, embeds=embeds, components=components, mention=mention))
        return str(self.n)
    async def edit(self, mid, **f): self.edits.append((mid, f))
    async def react(self, mid, e): self.reacts.append((mid, e))
    async def respond(self, i, kind, data): self.responds.append((kind, data))


def agent(status, seq=1, pane="w1:p1"):
    return {"pane_id": pane, "agent": "claude", "name": "dev", "agent_status": status, "state_change_seq": seq}


def run(c): return asyncio.run(c)


class BridgeTest(unittest.TestCase):
    def setUp(self):
        self.s = Settings(TOKEN, CHAN, OWNER, "https://ovis.example", llm_base=None)
        self.h, self.d, self.store = FakeHerdr(), FakeDiscord(), Store(":memory:")
        self.t = 1000.0
        self.b = Bridge(self.s, self.h, self.d, self.store, clock=lambda: self.t)

    def tick(self, *agents):
        self.h.agents_list = list(agents)
        run(self.b.tick())
        run(self.b.drain())

    def test_question_needs_two_ticks_then_mentions_once(self):
        self.tick(agent("working"))
        self.tick(agent("blocked", 2))
        self.assertEqual(self.d.posts, [])  # anti-scintillement
        self.tick(agent("blocked", 2))
        self.assertTrue(self.d.posts[0]["mention"])
        self.assertIn("ovis.example/?pane=w1%3Ap1&view=chat", self.d.posts[0]["content"])
        self.assertEqual(len([p for p in self.d.posts if p["mention"]]), 1)
        btns = self.d.posts[-1]["components"][0]["components"]
        self.assertEqual(len(btns), 3)
        self.tick(agent("blocked", 2))
        self.assertEqual(len(self.d.posts), 2)  # pas de doublon

    def test_summary_has_no_mention_and_is_coalesced(self):
        self.tick(agent("working"))
        self.h.text = "Tâche terminée A"
        self.tick(agent("done", 2))
        self.assertFalse(self.d.posts[0]["mention"])
        self.tick(agent("working", 3))
        self.h.text = "Tâche terminée B"
        self.tick(agent("done", 4))
        self.assertEqual(len(self.d.posts), 1)  # édité, pas de nouvelle notification
        self.assertEqual(len(self.d.edits), 1)

    def test_identical_summary_suppressed(self):
        self.tick(agent("working")); self.h.text = "pareil"; self.tick(agent("done", 2))
        self.t += 999
        self.tick(agent("working", 3)); self.tick(agent("done", 4))
        self.assertEqual(len(self.d.posts), 1)

    def test_secrets_masked(self):
        self.tick(agent("working"))
        self.h.text = f"clé {TOKEN} et password=hunter2 et ghp_{'a'*30}"
        self.tick(agent("done", 2))
        out = str(self.d.posts)
        for leak in (TOKEN, "hunter2", "ghp_"):
            self.assertNotIn(leak, out)

    def _question(self):
        self.tick(agent("working")); self.tick(agent("blocked", 2)); self.tick(agent("blocked", 2))
        return self.d.posts[-1]["id"], self.d.posts[0]["id"]

    def test_reply_to_blocked_agent_sends_text_and_enter(self):
        self._question()
        self.h.agents_list = [agent("blocked", 2)]
        run(self.b.on_message({"id": "9", "channel_id": CHAN, "author": {"id": OWNER}, "content": "oui\ngo",
                               "message_reference": {"message_id": "1"}}))
        self.assertEqual(self.h.calls, [("text", "w1:p1", "oui go"), ("keys", "w1:p1", ("enter",))])
        self.assertIn(("9", "✅"), self.d.reacts)

    def test_reply_to_summary_prompts_agent(self):
        self.tick(agent("working")); self.h.text = "fini"; self.tick(agent("done", 2))
        self.h.agents_list = [agent("idle", 3)]
        run(self.b.on_message({"id": "9", "channel_id": CHAN, "author": {"id": OWNER}, "content": "continue",
                               "message_reference": {"message_id": "1"}}))
        self.assertEqual(self.h.calls, [("prompt", "w1:p1", "continue")])

    def test_stranger_and_shell_are_refused(self):
        self.tick(agent("working")); self.h.text = "fini"; self.tick(agent("done", 2))
        self.h.agents_list = [agent("idle", 3)]
        run(self.b.on_message({"id": "9", "channel_id": CHAN, "author": {"id": "999"}, "content": "x",
                               "message_reference": {"message_id": "1"}}))
        run(self.b.on_message({"id": "10", "channel_id": CHAN, "author": {"id": OWNER}, "content": "!rm -rf /",
                               "message_reference": {"message_id": "1"}}))
        self.assertEqual(self.h.calls, [])
        self.assertIn(("10", "❌"), self.d.reacts)

    def test_stale_question_reply_refused(self):
        self._question()
        self.h.agents_list = [agent("blocked", 5)]
        self.h.text = "Une autre question ?\n"
        run(self.b.on_message({"id": "9", "channel_id": CHAN, "author": {"id": OWNER}, "content": "oui",
                               "message_reference": {"message_id": "1"}}))
        self.assertEqual(self.h.calls, [])

    def inter(self, uid, mid):
        return {"id": "i", "token": "t", "type": 3, "member": {"user": {"id": uid}},
                "data": {"custom_id": "a:2"}, "message": {"id": mid, "content": "q"}}

    def test_button_flow_and_owner_restriction(self):
        last, _ = self._question()
        self.h.agents_list = [agent("blocked", 2)]
        run(self.b.on_interaction(self.inter("999", last)))
        self.assertEqual(self.h.calls, [])
        run(self.b.on_interaction(self.inter(OWNER, last)))
        self.assertEqual(self.h.calls, [("keys", "w1:p1", ("3",))])
        self.assertEqual(self.d.responds[-1][0], 7)

    def test_summary_embed_layout(self):
        self.tick(agent("working")); self.h.text = "⏺ Fini\n  détail"; self.tick(agent("done", 2))
        e = self.d.posts[0]["embeds"][0]
        self.assertEqual(e["description"], "Fini\ndétail")
        self.assertIn("ovis.example", e["url"])
        self.assertNotIn("fields", e)

    def test_summary_uses_llm_on_last_turn_only(self):
        import herdr_discord_bridge.bridge as br
        seen = {}

        async def fake(text, base, model, key, timeout=20):
            seen["text"] = text
            return "- a modifié X\n- tests OK"
        old, br.summarize = br.summarize, fake
        self.addCleanup(setattr, br, "summarize", old)
        self.h.text = "❯ ancienne demande\nvieille réponse\n❯ nouvelle demande\n⏺ travail fait"
        self.tick(agent("working")); self.tick(agent("done", 2))
        self.assertNotIn("ancienne", seen["text"])
        self.assertIn("nouvelle demande", seen["text"])
        self.assertEqual(self.d.posts[0]["embeds"][0]["description"], "- a modifié X\n- tests OK")

    def test_summary_fallback_when_llm_down(self):
        import herdr_discord_bridge.bridge as br

        async def down(*a, **k): return None
        old, br.summarize = br.summarize, down
        self.addCleanup(setattr, br, "summarize", old)
        self.h.text = "⏺ résultat court"
        self.tick(agent("working")); self.tick(agent("done", 2))
        self.assertEqual(self.d.posts[0]["embeds"][0]["description"], "résultat court")

    def modal_submit(self, uid, mid, text):
        return {"id": "i", "token": "t", "type": 5, "member": {"user": {"id": uid}},
                "data": {"custom_id": f"r:{mid}", "components": [{"type": 1, "components": [
                    {"type": 4, "custom_id": "text", "value": text}]}]}}

    def test_modal_open_and_submit_on_question(self):
        last, _ = self._question()
        self.h.agents_list = [agent("blocked", 2)]
        run(self.b.on_interaction({**self.inter(OWNER, last), "data": {"custom_id": "m"}}))
        self.assertEqual(self.d.responds[-1][0], 9)
        run(self.b.on_modal(self.modal_submit(OWNER, last, "réponse libre")))
        self.assertEqual(self.h.calls, [("text", "w1:p1", "réponse libre"), ("keys", "w1:p1", ("enter",))])
        self.assertEqual(self.d.edits[-1][1], {"components": []})

    def test_modal_refuses_stranger_shell_and_summary_prompts(self):
        self.tick(agent("working")); self.h.text = "fini"; self.tick(agent("done", 2))
        self.assertEqual(self.d.posts[0]["components"][0]["components"][0]["custom_id"], "m")
        self.h.agents_list = [agent("idle", 3)]
        run(self.b.on_modal(self.modal_submit("999", "1", "x")))
        run(self.b.on_modal(self.modal_submit(OWNER, "1", "!ls")))
        self.assertEqual(self.h.calls, [])
        run(self.b.on_modal(self.modal_submit(OWNER, "1", "continue")))
        self.assertEqual(self.h.calls, [("prompt", "w1:p1", "continue")])

    def test_persistence_across_restart(self):
        import tempfile, os
        path = os.path.join(tempfile.mkdtemp(), "s.db")
        st = Store(path); st.add_message("42", "w1:p1", "question", "fp", [{"label": "x", "keys": ["1"]}])
        self.assertEqual(Store(path).message("42")["options"][0]["keys"], ["1"])

    def test_resolved_elsewhere_removes_buttons(self):
        self._question()
        self.tick(agent("working", 3))
        self.assertTrue(self.d.edits and self.d.edits[-1][1] == {"components": []})


class UnitTest(unittest.TestCase):
    def test_options(self):
        self.assertEqual([o["keys"] for o in parse_options(DIALOG)], [["1"], ["2"], ["3"]])
        self.assertEqual(parse_options("Continuer ? (y/n)")[0]["keys"], ["y", "enter"])
        self.assertEqual(parse_options("rien de spécial"), [])

    def test_chunks_keep_tail(self):
        parts, trunc = chunks("\n".join(f"ligne {i}" for i in range(2000)), 500, 3)
        self.assertTrue(trunc and "ligne 1999" in parts[-1] and len(parts) == 3)

    def test_markdown_rendering(self):
        raw = "⏺ Résultat\n  - point un\n  - point deux\n\n  │ vitest   │ 31 fichiers │\n  ├────┼────┤\n  │ build    │ exit 0      │"
        md = to_markdown(clean(raw))
        self.assertEqual(md, "Résultat\n- point un\n- point deux\n\nvitest | 31 fichiers\nbuild | exit 0")
        self.assertNotIn("│", md)
        self.assertEqual(to_markdown("```\ncode"), "```\ncode\n```")

    def test_strip_footer(self):
        raw = "Résultat utile\n\n✻ Sautéed for 2m 13s · done 9:44 PM\n\n❯\n\n  ⏵⏵ auto mode on (shift+tab to cycle)"
        self.assertEqual(strip_footer(raw), "Résultat utile")

    def test_validate_and_clean(self):
        self.assertIsNotNone(validate_reply("  !ls"))
        self.assertIsNone(validate_reply("bonjour"))
        self.assertNotIn("\x1b", clean("\x1b[31mrouge\x1b[0m"))


if __name__ == "__main__":
    unittest.main()
