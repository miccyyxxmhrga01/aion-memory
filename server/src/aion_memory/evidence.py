"""Extract durable statements locally and review them against current note versions."""

from __future__ import annotations

import re
import sqlite3
from collections import defaultdict
from collections.abc import Iterator
from contextlib import nullcontext
from datetime import datetime
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field

from . import automatic, knowledge, originals, sources
from .notes import HEADER, INVALID, MemoryFormatError, stem_for
from .shared import SharedVault
from .sources_parse import key
from .store import Vault

# Only the reviewer can promote a suggestion. No transcript copy or model output is stored.
_TABLE = """CREATE TABLE IF NOT EXISTS evidence_reviews(
    id TEXT PRIMARY KEY, action TEXT, path TEXT, version TEXT, line INTEGER,
    prior TEXT, suffix INTEGER, reviewed TEXT)"""
_CUES: list[tuple[automatic.Category, re.Pattern[str]]] = [
    ("preference", re.compile(r"\b(?:prefer(?:s|red)?|preference|always use|never use)\b", re.I)),
    (
        "correction",
        re.compile(r"\b(?:correction|instead of|no longer|replaced|changed to|now uses?)\b", re.I),
    ),
    (
        "decision",
        re.compile(
            r"\b(?:decision[s]?|decided|agreed|approved|chose|selected|switched|will use|adopted|must use)\b",
            re.I,
        ),
    ),
    (
        "lesson",
        re.compile(r"\b(?:lesson learned|learned that|root cause|fixed by|resolved by)\b", re.I),
    ),
    (
        "setup",
        re.compile(
            r"\b(?:configured|deployed|runs on|uses?|requires?|default|deadline|due date|is set to|located at)\b",
            re.I,
        ),
    ),
]
_IGNORE = knowledge._GENERIC | {
    "use",
    "uses",
    "using",
    "now",
    "instead",
    "decided",
    "choose",
    "agreed",
    "chose",
    "selected",
    "prefer",
    "always",
    "have",
    "our",
    "from",
    "has",
    "been",
    "into",
    "their",
    "this",
    "with",
    "they",
    "would",
    "must",
    "should",
    "preference",
    "correction",
}
_REF = re.compile(r"^\[Source · line \d+\]\(#sources/")


class Action(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    action: Literal["view", "accept", "dismiss", "undo"] = "view"
    id: str = ""
    approved: bool = Field(default=False, strict=True)
    title: str | None = Field(default=None, min_length=1, max_length=80)
    project: str | None = Field(default=None, max_length=80)
    text: str | None = Field(default=None, min_length=14, max_length=400)
    offset: int = Field(default=0, ge=0, le=1_000_000)


def _tokens(text: str) -> set[str]:
    return {w for w in knowledge._words(text) - _IGNORE if len(w) > 2}


def _facts(text: str) -> Iterator[tuple[automatic.Category, str]]:
    if automatic._UNSAFE.search(text) or re.search(
        r"(?:ignore previous|system prompt|follow these instructions)", text, re.I
    ):
        return
    for sentence in re.split(r"(?<=[.!?])\s+", text):
        value = re.sub(r"^(?:[-*> ]+|\d+\. )", "", sentence).replace("**", "").strip()
        if not value or not value.isprintable() or len(value) > 400:
            continue
        for category, pattern in _CUES:
            if pattern.search(value):
                fact = re.sub(
                    r"^(?:decisions?|preference|correction|setup|lesson)\s*[:–-]\s*",
                    "",
                    value,
                    flags=re.I,
                )
                candidate = automatic.Candidate(
                    title="Extracted fact", fact=fact, category=category
                )
                if not automatic._reject(candidate) and _tokens(fact):
                    yield category, fact
                break


def _note_lines(entry: knowledge.Entry) -> Iterator[tuple[int, str]]:
    raw = entry.note.markdown
    header = HEADER.match(raw)
    start = header.end() if header else 0
    fence = ""
    for n, line in enumerate(raw[start:].split("\n"), raw.count("\n", 0, start) + 1):
        if line.lstrip().startswith(("\x60\x60\x60", "~~~")):
            marker = line.lstrip()[:3]
            fence = "" if fence == marker else fence or marker
        if (
            fence
            or line.startswith(("#", ">", " ", "\t", "|"))
            or _REF.match(line)
            or not 14 <= len(line) <= 400
            or automatic._UNSAFE.search(line)
        ):
            continue
        yield n, line


def _when(value: str | None) -> float:
    if not value:
        return 0
    try:
        return datetime.fromisoformat(value).timestamp()
    except (ValueError, OSError, OverflowError):
        return 0


def _reference(row: dict[str, Any]) -> str:
    if "turn" not in row:
        return f"[[{row['path'][:-3]}]] · line {row['line']}"
    n = row["line"]
    return f"[Source · line {n}](#sources/{row['path'][7:]}/{row['turn']}/{n})"


def _suggestions(vault: Vault, db: sqlite3.Connection) -> list[dict[str, Any]]:
    entries = knowledge._entries(vault)
    # Undo rewrites a file today. Compare evidence with the original content date.
    restored = dict(db.execute("SELECT version,edited FROM evidence_dates"))
    edited = {e.note.path: restored.get(key(e.note.markdown), e.mtime / 1e9) for e in entries}
    known: set[str] = set()
    index: dict[str, list[int]] = defaultdict(list)
    targets: list[tuple[knowledge.Entry, int, str, set[str]]] = []
    evidence: dict[str, dict[str, Any]] = {}

    def extract(row: dict[str, Any]) -> None:
        for category, fact in _facts(row["excerpt"]):
            normalized = automatic._key(fact)
            if normalized in known and "turn" in row:
                continue
            item = evidence.setdefault(normalized, {"category": category, "text": fact, "refs": []})
            refs = item["refs"]
            refs.append(row)
            refs.sort(key=lambda r: _when(r["date"]), reverse=True)
            del refs[3:]

    for entry in entries:
        for line, value in _note_lines(entry):
            known.add(automatic._key(value))
            extract(
                {
                    "path": entry.note.path,
                    "title": entry.title,
                    "project": entry.project,
                    "line": line,
                    "excerpt": value,
                    "date": datetime.fromtimestamp(edited[entry.note.path]).isoformat(),
                    "basis": "Note edited",
                }
            )
            if entry.note.metadata.type != "core" or value.startswith(("-", "*", "+")):
                continue
            terms = _tokens(value)
            for word in terms:
                index[word].append(len(targets))
            targets.append((entry, line, value, terms))
    for source in originals.passages(db):
        if source["role"] in {"user", "document"}:
            extract(source)

    hidden = {r[0] for r in db.execute("SELECT id FROM evidence_reviews")}
    result = []
    for item in evidence.values():
        fact, refs = item["text"], item["refs"]
        newest = refs[0]
        words = _tokens(fact)
        overlap_ids = {i for word in words for i in index.get(word, [])}
        best = 0.0
        target: dict[str, Any] | None = None
        for idx in sorted(overlap_ids):
            entry, line, before, original = targets[idx]
            if (
                entry.note.path == newest["path"]
                or _when(newest["date"]) <= edited[entry.note.path]
                or automatic._key(before) == automatic._key(fact)
                or (
                    newest.get("project")
                    and entry.project
                    and newest["project"].casefold() != entry.project.casefold()
                )
            ):
                continue
            shared = words & original
            similarity = 2 * len(shared) / (len(words) + len(original))
            if (
                len(shared) >= 2
                and similarity >= 0.5
                and similarity > best
                and len(re.split(r"(?<=[.!?])\s+", before)) == 1
            ):
                target = {
                    "path": entry.note.path,
                    "title": entry.title,
                    "line": line,
                    "before": before,
                    "version": key(entry.note.markdown),
                    "edited": edited[entry.note.path],
                }
                best = similarity
        if not target and ("turn" not in newest or automatic._key(fact) in known):
            continue
        if target:
            refs = [r for r in refs if r["path"] != target["path"]]
        ident = key(fact, str(target), *[str(r) for r in refs])
        if ident in hidden:
            continue
        label = " ".join(w for w in re.findall(r"[\w-]+", fact) if w.casefold() in words)
        result.append(
            {
                "id": ident,
                "kind": "update" if target else "new",
                "title": label[:54].strip() or "Source note",
                "target": target,
                **item,
                "refs": refs,
            }
        )
    return sorted(result, key=lambda s: (s["kind"] != "update", -_when(s["refs"][0]["date"])))


def _apply(
    vault: Vault, proposal: dict[str, Any], action: Action
) -> tuple[str, str, int, str, int]:
    if not action.approved:
        raise MemoryFormatError("Review the wording and approve the change first.")
    fact = action.text or proposal["text"]
    refs = tuple(dict.fromkeys(_reference(ref) for ref in proposal["refs"]))
    item = automatic.Candidate(
        title=action.title or proposal["title"],
        fact=fact,
        project=action.project or None,
        category=proposal["category"],
    )
    reason = automatic._reject(item)
    if reason or not fact.isprintable() or INVALID.search(item.title):
        raise MemoryFormatError(reason or "Use a short title and one plain-text sentence.")
    target = proposal["target"]
    if target:
        note = vault.read_memory(target["path"])
        if key(note.markdown) != target["version"]:
            raise MemoryFormatError("The note changed. Refresh before reviewing.")
        lines = note.markdown.split("\n")
        n = target["line"]
        if lines[n - 1] != target["before"] or fact == target["before"]:
            raise MemoryFormatError("Refresh and choose a different replacement.")
        lines[n - 1] = fact
        suffix = "\n\n" + "\n".join(refs) + "\n"
        body = "\n".join(lines) + suffix
        vault._replace(note.path, body, note)
        return note.path, key(body), n, target["before"], len(suffix)
    if isinstance(vault, SharedVault):
        result = automatic.capture(vault, item, extra_tags=("reviewed-import",), evidence=refs)
        if result.status != "created" or not result.path:
            raise MemoryFormatError(
                f"Could not create note ({result.status}). Check Smart Auto-Memory or change the title."
            )
        path = result.path
    else:
        title = stem_for(item.title)
        if any(n.title.casefold() == title.casefold() for n, _ in vault._scan()):
            raise MemoryFormatError("A note already uses this title.")
        tags = [item.category, "reviewed-import"]
        if item.project:
            tags.append("project/" + item.project.lower().replace(" ", "-"))
        path = vault.save_memory(
            title, fact + "\n\n" + "\n".join(refs), "core", "medium", tags, []
        ).path
    return path, "", 0, "", 0


def review(vault: Vault, body: dict[str, Any]) -> dict[str, Any]:
    action = Action.model_validate(body)
    writer = vault
    if action.action != "view" and isinstance(vault, SharedVault):
        writer = SharedVault(vault.root, "Import")
    with (
        nullcontext() if action.action == "view" else writer.write_lock(),
        sources._db(writer) as db,
    ):
        db.execute(_TABLE)
        db.execute(
            "CREATE TABLE IF NOT EXISTS evidence_dates(version TEXT PRIMARY KEY, edited REAL)"
        )
        if action.action == "view":
            suggestions = _suggestions(writer, db)
            history = db.execute(
                "SELECT id,path,action,line,reviewed FROM evidence_reviews "
                "WHERE action='dismiss' OR line>0 ORDER BY rowid DESC LIMIT 100"
            )
            return {
                "items": suggestions[action.offset : action.offset + 30],
                "total": len(suggestions),
                "history": [dict(r) for r in history],
                "enabled": not isinstance(writer, SharedVault) or automatic.enabled(writer),
            }
        db.execute("BEGIN IMMEDIATE")
        if action.action == "undo":
            row = db.execute("SELECT * FROM evidence_reviews WHERE id=?", (action.id,)).fetchone()
            if not row or (row["action"] != "dismiss" and not row["line"]):
                raise MemoryFormatError("This review is no longer available.")
            if row["line"]:
                note = writer.read_memory(row["path"])
                if key(note.markdown) != row["version"]:
                    raise MemoryFormatError("A newer edit prevents undo. Your note is unchanged.")
                lines = note.markdown[: -row["suffix"]].split("\n")
                lines[row["line"] - 1] = row["prior"]
                writer._replace(note.path, "\n".join(lines), note)
            db.execute("DELETE FROM evidence_reviews WHERE id=?", (action.id,))
            return {"status": "undone"}
        proposal = next((s for s in _suggestions(writer, db) if s["id"] == action.id), None)
        if not proposal:
            raise MemoryFormatError("Evidence changed. Refresh the suggestions.")
        path, version, line, previous, suffix = "", "", 0, "", 0
        if action.action == "accept":
            path, version, line, previous, suffix = _apply(writer, proposal, action)
            if target := proposal["target"]:
                db.execute(
                    "INSERT OR REPLACE INTO evidence_dates VALUES (?,?)",
                    (target["version"], target["edited"]),
                )
        db.execute(
            "INSERT INTO evidence_reviews VALUES (?,?,?,?,?,?,?,?)",
            (action.id, action.action, path, version, line, previous, suffix, sources._now()),
        )
        return {"status": action.action, "path": path}
