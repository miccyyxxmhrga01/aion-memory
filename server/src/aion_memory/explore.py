"""Local dashboard data. Archived originals never enter the MCP knowledge API."""

from __future__ import annotations

from typing import Any

from . import knowledge, organize, sources
from .notes import MemoryFormatError
from .store import Vault


def dashboard(vault: Vault, action: str, body: dict[str, Any]) -> object:
    if action == "evidence":
        from .evidence import review

        return review(vault, body)
    if action == "clusters":
        from .clusters import groups

        return groups(vault)
    if action == "originals":
        return sources.summaries(vault)
    if action == "ask":
        archive = body.pop("include_archive", False)
        if not isinstance(archive, bool):
            raise MemoryFormatError("Choose whether to include sources.")
        since, until = body.pop("source_since", None), body.pop("source_until", None)
        period = knowledge.Scope(since=since, until=until)
        paths = body.pop("paths", None)
        if paths is not None and (
            not isinstance(paths, list) or any(not isinstance(path, str) for path in paths)
        ):
            raise MemoryFormatError("Invalid selection.")
        return knowledge.ask(
            vault,
            knowledge.Question.model_validate(body),
            allowed=None if paths is None else set(paths),
            include_archive=archive,
            period=(period.since, period.until),
        )
    if action == "index":
        entries = knowledge._entries(vault)
        labels = organize.labels(vault, entries)
        rows = []
        for item in entries:
            note = item.note
            label = labels.get(note.path, {})
            rows.append(
                {
                    "path": note.path,
                    "title": item.title,
                    "assistant": item.author,
                    "project": item.project,
                    "kind": note.metadata.type,
                    "folder": label.get("folder") or note.path.split("/")[0],
                    "tags": sorted(set(note.metadata.tags).union(label.get("tags", []))),
                    "created": note.metadata.created.isoformat(),
                    "modified": item.day.isoformat(),
                }
            )
        return rows
    if action == "archive":
        query = body.get("query")
        if not isinstance(query, str) or not 1 <= len(query.strip()) <= 512:
            raise MemoryFormatError("Enter a search term of up to 512 characters.")
        return sources.search(vault, query.strip(), 10)
    if action == "related":
        return knowledge.related(vault, knowledge.Related.model_validate(body))
    raise MemoryFormatError("Unknown dashboard action.")
