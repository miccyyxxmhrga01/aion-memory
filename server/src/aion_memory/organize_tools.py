"""Vault-local evaluation results and reversible virtual folder arrangements."""

from __future__ import annotations

from collections import Counter, defaultdict
from datetime import UTC, datetime
from typing import Any, Literal
from uuid import uuid4

from pydantic import BaseModel, ConfigDict, Field

from .notes import MemoryFormatError


class Strict(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, str_strip_whitespace=True)


class Rating(Strict):
    note: str
    tag: str
    correct: bool | None = None


class Run(Strict):
    id: str
    saved: str
    model: str
    config: str
    total: int
    covered: int
    ratings: list[Rating]


class Tree(Strict):
    id: str
    saved: str
    name: str
    folders: dict[str, str]


class Tools(Strict):
    runs: list[Run] = Field(default_factory=list)
    trees: list[Tree] = Field(default_factory=list)
    placements: dict[str, str] = Field(default_factory=dict)


class Operation(Strict):
    expected: str
    op: Literal["sample", "grade", "snapshot", "merge", "restore"]
    id: str = ""
    size: int = Field(default=10, ge=1, le=50)
    rating: int = Field(default=0, ge=0)
    correct: bool | None = None
    source: str = ""
    destination: str = ""
    name: str = Field(default="", max_length=60)


def describe(state: Tools, keys: list[str], folders: dict[str, str]) -> dict[str, Any]:
    indices = {k: i for i, k in enumerate(keys)}
    runs = []
    for run in state.runs:
        judged = [r for r in run.ratings if r.correct is not None]
        counts = Counter(r.tag for r in run.ratings if r.correct is not False)
        runs.append(
            {
                **run.model_dump(exclude={"ratings"}),
                "judged": len(judged),
                "correct": sum(r.correct is True for r in judged),
                "suggested": [tag for tag, n in counts.most_common(5) if n >= 2],
                "ratings": [
                    {"index": indices.get(r.note), "tag": r.tag, "correct": r.correct}
                    for r in run.ratings
                ],
            }
        )
    trees = []
    for tree in state.trees:
        changes = [
            {"index": i, "folder": tree.folders[k]}
            for i, (k, current) in enumerate(folders.items())
            if k in tree.folders and tree.folders[k] != current
        ]
        trees.append(
            {
                "id": tree.id,
                "name": tree.name,
                "saved": tree.saved,
                "count": len(tree.folders),
                "missing": len(tree.folders.keys() - folders.keys()),
                "changes": changes,
            }
        )
    return {"runs": runs, "trees": trees}


def apply(
    state: Tools,
    request: Operation,
    view: dict[str, Any],
    keys: list[str],
    identities: list[str],
    config: str,
) -> None:
    now = datetime.now(UTC).isoformat()
    notes = view["notes"]
    if request.op == "sample":
        if not notes or not view["available"]:
            raise MemoryFormatError("Choose an available model and add notes before sampling.")
        # Stable hashed identities keep the sample comparable across model/rule changes.
        sample = sorted(range(len(notes)), key=lambda i: identities[i])[: request.size]
        tags: dict[int, set[str]] = defaultdict(set)
        for i in sample:
            tags[i].update(notes[i]["automatic_tags"])
        for proposal in view["suggestions"]:
            tags[proposal["index"]].update(proposal["tags"])
        ratings = [Rating(note=keys[i], tag=tag) for i in sample for tag in sorted(tags[i])]
        sample_run = Run(
            id=uuid4().hex,
            saved=now,
            model=view["settings"]["model"],
            config=config[:8],
            total=len(sample),
            covered=sum(bool(tags[i]) for i in sample),
            ratings=ratings,
        )
        state.runs = [sample_run, *state.runs[:9]]
        return
    if request.op == "grade":
        run = next((r for r in state.runs if r.id == request.id), None)
        if (
            not run
            or request.rating >= len(run.ratings)
            or run.ratings[request.rating].note not in keys
        ):
            raise MemoryFormatError("The sampled note or run has changed. Start a new sample.")
        run.ratings[request.rating].correct = request.correct
        return

    current = {key: note["folder"] for key, note in zip(identities, notes, strict=True)}
    if not current:
        raise MemoryFormatError("Add notes before saving a layout.")
    changes: dict[str, str] = {}
    if request.op == "restore":
        tree = next((t for t in state.trees if t.id == request.id), None)
        if not tree:
            raise MemoryFormatError("Choose a saved folder layout.")
        changes = {k: v for k, v in tree.folders.items() if k in current and current[k] != v}
        name = "Before restore"
    elif request.op == "merge":
        src, dst = request.source, request.destination
        if (
            src not in current.values()
            or dst not in current.values()
            or dst.startswith(src + "/")
            or src == dst
        ):
            raise MemoryFormatError("Choose two different folders outside the same source branch.")
        changes = {
            k: dst + v[len(src) :]
            for k, v in current.items()
            if v == src or v.startswith(src + "/")
        }
        name = "Before merge"
    else:
        name = request.name or "Saved layout"
    if not changes and request.op != "snapshot":
        raise MemoryFormatError("That layout already matches the current folders.")
    if not name.isprintable() or any(len(v) > 255 for v in changes.values()):
        raise MemoryFormatError("Use shorter, printable folder names.")
    saved = Tree(id=uuid4().hex, saved=now, name=name, folders=current)
    state.trees = [saved, *state.trees[:9]]
    state.placements = {k: v for k, v in state.placements.items() if k in current}
    for i, ident in enumerate(identities):
        if ident in changes:
            if changes[ident] == notes[i]["default_folder"]:
                state.placements.pop(ident, None)
            else:
                state.placements[ident] = changes[ident]
