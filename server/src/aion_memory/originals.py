"""Local-only, turn-addressed passages. No downloaded models or persistent search index."""

from __future__ import annotations

import sqlite3
from collections.abc import Iterator
from datetime import UTC, date, datetime
from typing import Any

from . import knowledge, sources
from .store import Vault


def timestamp(value: str) -> str | None:
    try:
        instant = datetime.fromisoformat(value)
        return instant.astimezone(UTC).isoformat() if instant.tzinfo else instant.isoformat()
    except (ValueError, OverflowError, OSError):
        return None


def passages(
    db: sqlite3.Connection, period: tuple[date | None, date | None] = (None, None)
) -> Iterator[dict[str, Any]]:
    """Preserve the actual turn, author, date provenance and original line number."""
    start, end = period
    for row in db.execute(
        """SELECT t.id,t.source,t.title,t.created,b.kind,m.turn,m.pos,m.sent,m.role,m.author,m.text
           FROM threads t JOIN batches b ON b.id=t.batch JOIN turns m ON m.thread=t.id
           WHERE t.excluded=0 ORDER BY t.rowid,m.pos"""
    ):
        instant = timestamp(row["sent"])
        if start or end:
            if not instant:
                continue
            day = date.fromisoformat(instant[:10])
            if (start and day < start) or (end and day > end):
                continue
        basis = "Received" if row["kind"] == "live" else "Source date"
        common = {
            "path": "source:" + row["id"],
            "title": row["title"],
            "turn": row["turn"],
            "source": row["source"],
            "role": row["role"],
            "author": row["author"],
            "date": instant,
            "basis": basis if instant else "Undated",
            "sent": row["sent"],
            "pos": row["pos"],
        }
        for number, line in enumerate(row["text"].splitlines(), 1):
            for chunk in knowledge._chunks(line.strip()):
                yield {**common, "line": number, "excerpt": chunk}


def find(
    vault: Vault,
    request: knowledge.Question,
    weights: dict[str, float],
    period: tuple[date | None, date | None],
) -> list[dict[str, Any]]:
    best: list[dict[str, Any]] = []
    batch: list[dict[str, Any]] = []

    def flush() -> None:
        texts = [row["excerpt"] for row in batch]
        # Do not let a conversation title (often its first prompt) match every reply.
        labels = [
            knowledge._words(row["title"]) if row["pos"] == 0 and row["line"] == 1 else set()
            for row in batch
        ]
        _, matches = knowledge.rank_texts(request, texts, labels, weights)
        candidates = {(row["path"], row["turn"]): row for row in best}
        for index, score, cosine in matches:
            hit = batch[index]
            ref = hit["path"], hit["turn"]
            if ref not in candidates or (
                request.order != "first" and score > candidates[ref]["score"]
            ):
                candidates[ref] = {**hit, "score": score, "similarity": cosine}
        best[:] = knowledge.ordered(list(candidates.values()), request)
        batch.clear()

    with sources._db(vault) as db:
        for row in passages(db, period):
            batch.append(row)
            if len(batch) == 256:
                flush()
        if batch:
            flush()
    return best
