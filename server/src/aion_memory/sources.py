"""A dashboard-only source archive per vault. No shared note or MCP writes."""

from __future__ import annotations

import base64
import hashlib
import os
import re
import sqlite3
from collections.abc import Iterator
from contextlib import contextmanager
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from . import sources_local as local
from . import sources_online
from .notes import MemoryFormatError
from .sources_parse import FORMATS, MAX_BYTES, Thread, Turn, key, parse, stamp
from .store import Vault, _validate_entry

_SCHEMA = """
CREATE TABLE IF NOT EXISTS batches(
    id TEXT PRIMARY KEY, label TEXT, kind TEXT, path TEXT, updated TEXT);
CREATE TABLE IF NOT EXISTS files(
    batch TEXT REFERENCES batches(id) ON DELETE CASCADE, name TEXT, fingerprint TEXT,
    PRIMARY KEY(batch,name));
CREATE TABLE IF NOT EXISTS threads(
    id TEXT PRIMARY KEY, batch TEXT REFERENCES batches(id) ON DELETE CASCADE, title TEXT,
    source TEXT, created TEXT, updated TEXT, count INTEGER, excluded INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS batch_threads ON threads(batch);
CREATE TABLE IF NOT EXISTS turns(
    thread TEXT REFERENCES threads(id) ON DELETE CASCADE, pos INTEGER, turn TEXT,
    role TEXT, author TEXT, sent TEXT, text TEXT, parent TEXT, PRIMARY KEY(thread,pos));
CREATE INDEX IF NOT EXISTS thread_turn ON turns(thread,turn);
"""


def _now() -> str:
    return datetime.now(UTC).isoformat()


def _path(vault: Vault) -> Path:
    base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local" / "share")
    if not base.is_absolute() or base.drive.startswith("\\\\"):
        raise MemoryFormatError("Select local app storage.")
    base = base.resolve()
    if (base / "Aion" / "sources").is_relative_to(vault.root):
        raise MemoryFormatError("The archive must stay outside the vault.")
    for part in ("Aion", "sources"):
        base /= part
        base.mkdir(mode=0o700, parents=True, exist_ok=True)
        _validate_entry(base, directory=True)
    path = base / (key(os.path.normcase(vault.root)) + ".sqlite3")
    for suffix in ("", "-journal", "-wal", "-shm"):
        try:
            _validate_entry(Path(str(path) + suffix))
        except FileNotFoundError:
            pass
    return path


@contextmanager
def _db(vault: Vault) -> Iterator[sqlite3.Connection]:
    db = sqlite3.connect(_path(vault), timeout=10)
    try:
        db.row_factory = sqlite3.Row
        db.create_function("fold", 1, str.casefold)
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("PRAGMA secure_delete=ON")
        db.executescript(_SCHEMA)
        with db:
            yield db
    finally:
        db.close()


def _batch(db: sqlite3.Connection, kind: str, label: str, ref: str, path: str = "") -> str:
    batch = key(kind, ref)
    db.execute(
        "INSERT INTO batches VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET "
        "updated=excluded.updated",
        (batch, label, kind, path, _now()),
    )
    return batch


def _save(
    db: sqlite3.Connection, batch: str, item: Thread, origin: str = "", *, live: bool = False
) -> dict[str, Any]:
    thread = key(batch, origin, item.ref)
    existing = db.execute("SELECT * FROM threads WHERE id=?", (thread,)).fetchone()
    result = {"id": thread, "excluded": bool(existing and existing["excluded"]), "changed": False}
    if result["excluded"]:
        return result
    now = _now()
    created = item.created or item.turns[0].sent or (existing["created"] if existing else now)
    old: list[sqlite3.Row] = []
    if existing and live:
        old = db.execute(
            "SELECT role,text,sent FROM turns WHERE thread=? ORDER BY pos", (thread,)
        ).fetchall()
        if len(old) >= len(item.turns) and all(
            (turn.role, turn.text) == (prev["role"], prev["text"])
            for turn, prev in zip(item.turns, old, strict=False)
        ):
            return result
    db.execute(
        "INSERT OR REPLACE INTO threads VALUES(?,?,?,?,?,?,?,0)",
        (thread, batch, item.title[:250], item.source, created, now, len(item.turns)),
    )
    refs = {turn.ref: key(thread, turn.ref) for turn in item.turns if turn.ref}
    rows = []
    for pos, t in enumerate(item.turns):
        if "\x00" in t.text:
            raise MemoryFormatError("Text contains unexpected binary data.")
        turn_id = refs.get(t.ref) or key(thread, str(pos))
        sent = t.sent
        if live:
            sent = (
                old[pos]["sent"]
                if pos < len(old) and old[pos]["role"] == t.role and old[pos]["text"] == t.text
                else now
            )
        rows.append(
            (thread, pos, turn_id, t.role, t.author[:250], sent, t.text, refs.get(t.parent))
        )
    db.executemany("INSERT INTO turns VALUES(?,?,?,?,?,?,?,?)", rows)
    result["changed"] = True
    return result


def insert_live(vault: Vault, thread: str, provider: str, messages: list[dict[str, str]]) -> object:
    if not thread or not provider or not messages or len(provider) > 80 or len(thread) > 2048:
        raise MemoryFormatError("Missing or invalid conversation details.")
    turns = []
    for pos, message in enumerate(messages):
        role, text = message.get("role"), message.get("text")
        if role not in ("user", "assistant") or not isinstance(text, str) or not text.strip():
            raise MemoryFormatError("Expected a human or assistant message.")
        turns.append(Turn(text, role, "", "", str(pos), str(pos - 1)))
    with _db(vault) as db:
        batch = _batch(db, "live", provider, provider)
        return _save(db, batch, Thread(turns[0].text[:90], provider, turns, thread), live=True)


def summaries(vault: Vault) -> list[dict[str, Any]]:
    with _db(vault) as db:
        return [
            dict(row)
            for row in db.execute(
                "SELECT id,title,source,created FROM threads WHERE excluded=0 ORDER BY updated DESC"
            )
        ]


def search(
    vault: Vault,
    query: str,
    limit: int = 50,
    *,
    role: str = "",
    source: str = "",
    offset: int = 0,
    messages: bool = False,
) -> list[dict[str, Any]]:
    """Find matching turns, optionally grouped by thread for dashboard summaries."""
    terms = query.casefold().split()
    if len(terms) > 20 or len(query) > 512:
        raise MemoryFormatError("Search with up to 20 terms and 512 characters.")
    params: dict[str, Any] = {
        "role": role,
        "source": source,
        "limit": max(1, min(limit, 200)),
        "offset": offset,
    }
    conditions = ["t.excluded=0", "(:source='' OR t.source=:source)"]
    if role:
        conditions.append("m.role=:role")
    for i, term in enumerate(terms):
        params[f"t{i}"] = term
        # A live thread's title comes from the first message. Do not attribute it
        # to another speaker or match every subsequent reply in that conversation.
        title = "" if role else "(CASE WHEN m.pos=0 THEN t.title ELSE '' END)||' '||"
        conditions.append(
            f"instr(fold({title}t.source||' '||m.author||' '||m.sent||' '||m.text),:t{i})>0"
        )
    if not role and not terms:
        conditions.append("m.pos=0")
    # SQLite selects the bare result columns from the row with min(pos).
    sql = """SELECT t.id,title,source,created,t.count,batch,turn,role,author,sent,
        m.text,min(m.pos) as pos FROM threads t JOIN turns m ON t.id=m.thread WHERE """
    sql += " AND ".join(conditions)
    sql += " GROUP BY t.id,m.pos" if messages else " GROUP BY t.id"
    sql += " ORDER BY t.updated DESC,t.id,pos LIMIT :limit OFFSET :offset"
    items = []
    with _db(vault) as db:
        for row in db.execute(sql, params):
            item = dict(row)
            text = item.pop("text")
            folded = text.casefold()
            hit = min((folded.index(term) for term in terms if term in folded), default=0)
            start = max(0, hit - 60)
            item["snippet"] = ("…" if start else "") + text[start : start + 240]
            items.append(item)
    return items


def _monitor(vault: Vault, db: sqlite3.Connection, batch: str) -> dict[str, int]:
    attached = db.execute(
        "SELECT path FROM batches WHERE id=? AND kind='folder'", (batch,)
    ).fetchone()
    if not attached:
        raise MemoryFormatError("Folder is no longer monitored.")
    root = local.folder(vault, attached["path"])
    known = dict(db.execute("SELECT name,fingerprint FROM files WHERE batch=?", (batch,)))
    changed = skipped = 0
    for path in local.files(root, FORMATS):
        relative = path.relative_to(root).as_posix()
        info = path.lstat()
        fingerprint = f"{info.st_mtime_ns}:{info.st_size}"
        if known.get(relative) == fingerprint:
            continue
        if changed + skipped >= 10:
            break
        db.execute("SAVEPOINT monitored_file")
        try:
            _validate_entry(path)
            with path.open("rb") as file:
                if not os.path.samestat(info, os.fstat(file.fileno())) or path.resolve() != path:
                    raise MemoryFormatError("File changed during import.")
                data = file.read(MAX_BYTES + 1)
            items = parse(relative, data)
            for item in items:
                _save(db, batch, item, relative)
            changed += 1
        except (MemoryFormatError, OSError, UnicodeError):
            db.execute("ROLLBACK TO monitored_file")
            skipped += 1
        db.execute("INSERT OR REPLACE INTO files VALUES(?,?,?)", (batch, relative, fingerprint))
        db.execute("RELEASE monitored_file")
    return {"changed": changed, "skipped": skipped}


def _string(body: dict[str, Any], field: str) -> str:
    value = body.get(field, "")
    if not isinstance(value, str):
        raise MemoryFormatError("Expected a text field.")
    return value.strip()


def _handle(vault: Vault, action: str, body: dict[str, Any]) -> object:
    item_id = _string(body, "id")
    offset = body.get("offset", 0)
    if type(offset) is not int or not 0 <= offset <= 100000000:
        raise MemoryFormatError("Invalid result offset.")
    if action == "search":
        return search(
            vault,
            _string(body, "query"),
            role=_string(body, "role"),
            source=_string(body, "source"),
            offset=offset,
            messages=True,
            limit=51,
        )
    with _db(vault) as db:
        if action == "list":
            return {
                "batches": [
                    dict(row)
                    for row in db.execute(
                        "SELECT b.id,b.label,b.kind,b.path,count(t.id) AS count FROM batches b "
                        "LEFT JOIN threads t ON b.id=t.batch GROUP BY b.id ORDER BY b.updated DESC"
                    )
                ],
                "excluded": [
                    dict(row)
                    for row in db.execute("SELECT id,source,created FROM threads WHERE excluded=1")
                ],
                "sources": [
                    row[0]
                    for row in db.execute(
                        "SELECT DISTINCT source FROM threads WHERE excluded=0 ORDER BY source"
                    )
                ],
            }
        if action == "read":
            row = db.execute(
                "SELECT * FROM threads WHERE id=? AND excluded=0", (item_id,)
            ).fetchone()
            if not row:
                raise MemoryFormatError("This conversation or document is no longer available.")
            turn = _string(body, "turn")
            if turn:
                found = db.execute(
                    "SELECT pos FROM turns WHERE thread=? AND turn=?", (item_id, turn)
                ).fetchone()
                if not found:
                    raise MemoryFormatError("This message is no longer available.")
                offset = found["pos"] // 50 * 50
            return {
                **dict(row),
                "offset": offset,
                "turns": [
                    dict(r)
                    for r in db.execute(
                        "SELECT * FROM turns WHERE thread=? ORDER BY pos LIMIT 50 OFFSET ?",
                        (item_id, offset),
                    )
                ],
            }
        if action == "exclude":
            db.execute("UPDATE threads SET excluded=1,title='',count=0 WHERE id=?", (item_id,))
            db.execute("DELETE FROM turns WHERE thread=?", (item_id,))
            return {"excluded": True}
        if action == "allow":
            db.execute("DELETE FROM threads WHERE excluded=1 AND id=?", (item_id,))
            return {"excluded": False}
        if action == "remove":
            db.execute("DELETE FROM batches WHERE id=?", (item_id,))
            return {"removed": True}
        if action == "poll":
            return _monitor(vault, db, item_id)
        if action == "folder":
            root = local.folder(vault, _string(body, "path"))
            batch = _batch(db, "folder", root.name, os.path.normcase(root), str(root))
            return _monitor(vault, db, batch)
        if action == "file":
            name = _string(body, "name")
            if not re.fullmatch(r"[^/\\:]{1,255}", name) or not name.isprintable():
                raise MemoryFormatError("Choose a file by name.")
            data = base64.b64decode(_string(body, "content"), validate=True)
            items = parse(name, data)
            batch = _batch(db, "file", name, key(name, hashlib.sha256(data).hexdigest()))
        elif action == "git":
            root = local.folder(vault, _string(body, "path"))
            commits = []
            for record in local.git_log(root).split("\x1e")[1:]:
                sha, author, sent, message, paths = record.split("\x00", 4)
                text = f"{sha}\n{message.strip()}\n\n{paths.strip()}"
                commits.append(Turn(text, "document", author, stamp(sent), sha))
            if not commits:
                raise MemoryFormatError("No commits found in this repository.")
            items = [Thread(root.name, "Git", commits)]
            batch = _batch(db, "git", root.name, os.path.normcase(root))
        elif action == "online":
            source, target = _string(body, "source"), _string(body, "target")
            items = sources_online.fetch(source, _string(body, "token"), target)
            batch = _batch(
                db, "online", items[0].title if len(items) == 1 else source, key(source, target)
            )
        else:
            raise MemoryFormatError("Unknown source command.")
        saved = [_save(db, batch, item) for item in items]
        return {
            "id": next((r["id"] for r in saved if not r["excluded"]), ""),
            "changed": sum(r["changed"] for r in saved),
        }


def handle(vault: Vault, action: str, body: dict[str, Any]) -> object:
    try:
        return _handle(vault, action, body)
    except MemoryFormatError:
        raise
    except (ValueError, OSError, sqlite3.Error, OverflowError):
        raise MemoryFormatError(
            "Source unavailable. Check the path, file or local storage."
        ) from None
