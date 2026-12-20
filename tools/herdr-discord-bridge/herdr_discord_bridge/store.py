"""Persistance SQLite (WAL) : correspondances message Discord <-> pane Herdr, état des panes."""
from __future__ import annotations

import json
import sqlite3
import time
from pathlib import Path

_SCHEMA = """
CREATE TABLE IF NOT EXISTS messages(
  message_id TEXT PRIMARY KEY, pane_id TEXT NOT NULL, kind TEXT NOT NULL,
  fp TEXT, options TEXT, created REAL NOT NULL);
CREATE TABLE IF NOT EXISTS panes(
  pane_id TEXT PRIMARY KEY, status TEXT, q_seq INTEGER, q_fp TEXT, q_at REAL,
  open_q TEXT, summary_msg TEXT, summary_at REAL, summary_fp TEXT);
"""
_PANE_COLS = ("status", "q_seq", "q_fp", "q_at", "open_q", "summary_msg", "summary_at", "summary_fp")


class Store:
    def __init__(self, path: Path | str):
        if str(path) != ":memory:":
            Path(path).parent.mkdir(parents=True, exist_ok=True)
        self.db = sqlite3.connect(str(path))
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.executescript(_SCHEMA)
        self.db.execute("DELETE FROM messages WHERE created < ?", (time.time() - 14 * 86400,))
        self.db.commit()

    def pane(self, pane_id: str) -> dict | None:
        row = self.db.execute("SELECT * FROM panes WHERE pane_id=?", (pane_id,)).fetchone()
        return dict(row) if row else None

    def update_pane(self, pane_id: str, **fields) -> None:
        assert set(fields) <= set(_PANE_COLS)
        self.db.execute("INSERT OR IGNORE INTO panes(pane_id) VALUES(?)", (pane_id,))
        if fields:
            sets = ", ".join(f"{k}=?" for k in fields)
            self.db.execute(f"UPDATE panes SET {sets} WHERE pane_id=?", (*fields.values(), pane_id))
        self.db.commit()

    def add_message(self, message_id: str, pane_id: str, kind: str, fp: str | None = None,
                    options: list[dict] | None = None) -> None:
        self.db.execute("INSERT OR REPLACE INTO messages VALUES(?,?,?,?,?,?)",
                        (message_id, pane_id, kind, fp, json.dumps(options or []), time.time()))
        self.db.commit()

    def message(self, message_id: str) -> dict | None:
        row = self.db.execute("SELECT * FROM messages WHERE message_id=?", (message_id,)).fetchone()
        if not row:
            return None
        data = dict(row)
        data["options"] = json.loads(data["options"] or "[]")
        return data
