"""Live organization, isolated to the selected vault. No writes to managed notes."""

from __future__ import annotations

import hashlib
import json
import logging
import os
import tempfile
from collections import defaultdict
from datetime import date
from pathlib import Path
from typing import Any, Literal, Self

from pydantic import BaseModel, ConfigDict, Field, ValidationError, field_validator, model_validator

from . import organize_tools, project_files
from .knowledge import Entry, _entries
from .notes import MemoryFormatError, tag_name
from .organize_models import classify, topic_tags
from .organize_pages import pages
from .store import Vault, _validate_entry


class Strict(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, str_strip_whitespace=True)


class Label(Strict):
    folder: str = Field(default="", max_length=100)
    tags: list[str] = Field(default_factory=list, max_length=8)

    @field_validator("tags")
    @classmethod
    def validate_tags(cls, values: list[str]) -> list[str]:
        if any(len(tag) > 64 for tag in values):
            raise ValueError("Keep each tag under 65 characters.")
        return list(dict.fromkeys(map(tag_name, values)))

    @field_validator("folder")
    @classmethod
    def validate_folder(cls, value: str) -> str:
        if value and (
            not value.isprintable()
            or "\\" in value
            or ":" in value
            or any(not part.strip(" .") for part in value.split("/"))
        ):
            raise ValueError("Use a virtual folder such as Work/Design.")
        return value


class Rule(Label):
    field: Literal["contains", "project", "tag", "similar"]
    match: str = Field(min_length=1, max_length=180)
    automatic: bool = False

    @model_validator(mode="after")
    def validate_rule(self) -> Self:
        if not self.tags and not self.folder:
            raise ValueError("Choose a folder or at least one tag.")
        if self.field == "tag":
            self.match = tag_name(self.match)
        return self


class Settings(Strict):
    model: Literal["rules", "tfidf", "potion"] = "tfidf"
    days: int = Field(default=90, ge=1, le=3650)
    rules: list[Rule] = Field(default_factory=list, max_length=24)


class Review(Label):
    note: str
    outcome: Literal["accept", "reject", "current"]
    day: date
    prior_placement: str = ""


class State(organize_tools.Tools):
    settings: Settings = Field(default_factory=Settings)
    reviews: dict[str, Review] = Field(default_factory=dict)


class Configure(Strict):
    expected: str
    settings: Settings


class Decide(Strict):
    expected: str
    id: str
    outcome: Literal["accept", "reject", "current", "undo"]


def _key(*parts: str) -> str:
    return hashlib.sha256(json.dumps(parts, ensure_ascii=False).encode()).hexdigest()


def _storage(vault: Vault, *, create: bool = False) -> Path:
    base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local" / "share")
    if not base.is_absolute() or base.drive.startswith("\\\\"):
        raise MemoryFormatError("Organization requires a local data directory.")
    folder = base.resolve()
    if (folder / "Aion" / "organize").is_relative_to(vault.root):
        raise MemoryFormatError("Organization settings must stay outside the vault.")
    if create:
        folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for part in ("Aion", "organize"):
        folder /= part
        if create:
            folder.mkdir(mode=0o700, exist_ok=True)
        try:
            _validate_entry(folder, directory=True)
        except FileNotFoundError:
            if create:
                raise
    target = folder / (_key(os.path.normcase(vault.root)) + ".json")
    try:
        _validate_entry(target)
    except FileNotFoundError:
        pass
    return target


_MAX_BYTES = 8 * 1024 * 1024


def _load(vault: Vault) -> State:
    path = _storage(vault)
    try:
        if path.stat().st_size > _MAX_BYTES:
            raise MemoryFormatError("Organization settings exceed 8 MiB.")
        return State.model_validate_json(path.read_bytes())
    except FileNotFoundError:
        return State()
    except ValidationError as error:
        raise MemoryFormatError("Damaged organization settings. No changes were saved.") from error


def _save(vault: Vault, state: State) -> None:
    target = _storage(vault, create=True)
    content = state.model_dump_json().encode()
    if len(content) > _MAX_BYTES:
        raise MemoryFormatError("Organization settings exceed 8 MiB.")
    fd, name = tempfile.mkstemp(dir=target.parent, prefix=".organize-")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, target)
    finally:
        Path(name).unlink(missing_ok=True)


def _project(entry: Entry) -> str:
    if entry.project:
        return entry.project
    for tag in entry.note.metadata.tags:
        if tag.startswith("project/"):
            return tag.split("/", 1)[1]
    return entry.title if entry.note.metadata.type == "entity" else ""


def _default_folder(entry: Entry, project: str) -> str:
    if project:
        return f"Projects/{project}"
    topics = topic_tags(entry)
    if topics:
        return f"Topics/{topics[0]}"
    return {"core": "Notes", "entity": "Entities", "episodic": "Sessions"}[entry.note.metadata.type]


def _build(
    vault: Vault,
    state: State,
    entries: list[Entry],
    *,
    only_labels: bool = False,
    projects_only: bool = False,
) -> dict[str, Any]:
    settings = state.settings
    keys = [_key(e.note.path, e.note.markdown) for e in entries]
    identities = [_key(e.note.path, e.note.metadata.id) for e in entries]
    by_note: dict[str, list[tuple[str, Review]]] = defaultdict(list)
    for ident, review in state.reviews.items():
        by_note[review.note].append((ident, review))
    rules = settings.rules
    lightweight = only_labels or projects_only
    if lightweight:
        rules = [rule for rule in rules if rule.automatic]
    similar = list(dict.fromkeys(r.match for r in rules if r.field == "similar"))
    model = classify(
        entries,
        similar,
        settings.model if similar or not lightweight else "rules",
        suggest=not lightweight,
    )
    suggestions: list[dict[str, Any]] = []
    history: list[dict[str, Any]] = []
    notes: list[dict[str, Any]] = []
    today = date.today()
    names: dict[str, str] = {}
    for i, entry in enumerate(entries):
        note = entry.note
        project = _project(entry)
        project = names.setdefault(project.casefold(), project)
        tags = list(note.metadata.tags)
        reviewed_tags: list[str] = []
        folder = ""
        age = max(0, (today - entry.day).days)
        last_check = age
        reviewed_folder = ""
        proposals: list[tuple[Label, str, int | None]] = []
        for ident, review in by_note[keys[i]]:
            if review.outcome == "current":
                last_check = min(last_check, (today - review.day).days)
            if review.outcome == "accept":
                reviewed_folder = review.folder or reviewed_folder
                reviewed_tags.extend(review.tags)
            history.append(
                {
                    "id": ident,
                    "index": i,
                    "day": review.day.isoformat(),
                    "outcome": review.outcome,
                    "tags": review.tags,
                    "folder": review.folder,
                }
            )

        applied: list[int] = []
        for number, rule in enumerate(rules):
            reason = f"Rule {number + 1} · {rule.match}"
            if rule.field == "similar":
                if rule.match not in model.scores:
                    continue
                score = model.scores[rule.match][i]
                if not score >= model.threshold:
                    continue
                reason += f" · similarity {score:.2f}"
            elif rule.field == "project":
                if rule.match.casefold() != project.casefold():
                    continue
            elif rule.field == "tag":
                if rule.match not in note.metadata.tags:
                    continue
            elif rule.match.casefold() not in f"{entry.title}\n{note.content}".casefold():
                continue
            if rule.automatic:
                applied.append(number + 1)
                tags.extend(rule.tags)
                folder = folder or rule.folder
            else:
                proposals.append((rule, reason, None))
        default_folder = reviewed_folder or folder or _default_folder(entry, project)
        folder = state.placements.get(identities[i], default_folder)
        automatic_tags = sorted(set(tags) - set(note.metadata.tags) - set(reviewed_tags))
        tags = list(dict.fromkeys([*tags, *reviewed_tags]))
        if i in model.neighbors:
            j, tag, score = model.neighbors[i]
            proposals.append((Label(tags=[tag]), f"Similar to {entries[j].title} · {score:.2f}", j))
        elif i in model.keywords:
            keyword, count = model.keywords[i]
            proposals.append((Label(tags=[keyword]), f"Title keyword in {count} notes", None))
        offered: set[str] = set()
        for label, reason, source in proposals:
            additions = [tag for tag in label.tags if tag not in tags]
            destination = label.folder if label.folder != folder else ""
            if not additions and not destination:
                continue
            ident = _key(keys[i], "labels", destination, *sorted(additions))
            if ident in state.reviews or ident in offered:
                continue
            offered.add(ident)
            suggestions.append(
                {
                    "id": ident,
                    "index": i,
                    "reason": reason,
                    "tags": additions,
                    "folder": destination,
                    "source": source,
                }
            )
        stale = last_check >= settings.days
        notes.append(
            {
                "path": note.path,
                "title": entry.title,
                "project": project,
                "author": entry.author,
                "modified": entry.day.isoformat(),
                "tags": tags,
                "folder": folder,
                "applied": applied,
                "default_folder": default_folder,
                "automatic_tags": automatic_tags,
                "age": age,
                "stale": _key(keys[i], "current") if stale else None,
            }
        )
    if only_labels:
        return {n["path"]: {"folder": n["folder"], "tags": n["tags"]} for n in notes}
    if projects_only:
        return {"notes": notes, **pages(entries, notes, projects_only=True)}

    return {
        "expected": _key(os.path.normcase(vault.root), state.model_dump_json(), *keys),
        **organize_tools.describe(
            state, keys, {k: n["folder"] for k, n in zip(identities, notes, strict=True)}
        ),
        "settings": settings.model_dump(),
        "available": model.available,
        "suggestions": suggestions,
        "history": sorted(history, key=lambda h: h["day"], reverse=True),
        "notes": notes,
        **pages(entries, notes),
    }


def project_view(vault: Vault) -> dict[str, Any]:
    entries = _entries(vault)
    if not any(_project(e) for e in entries):
        return {"projects": []}
    return _build(vault, _load(vault), entries, projects_only=True)


def labels(vault: Vault, entries: list[Entry] | None = None) -> dict[str, dict[str, Any]]:
    """Include both authored and active organizer tags. Never include pending proposals."""
    return _build(
        vault, _load(vault), _entries(vault) if entries is None else entries, only_labels=True
    )


def active_tags(vault: Vault, entries: list[Entry]) -> dict[str, list[str]]:
    """Apply rules once to the original notes, before any search filters."""
    try:
        state = _load(vault)
    except (OSError, MemoryFormatError):
        logging.getLogger(__name__).warning("Organizer unavailable. Using authored tags.")
        return {}
    if not any(r.automatic and r.tags for r in state.settings.rules) and not any(
        r.outcome == "accept" and r.tags for r in state.reviews.values()
    ):
        return {}
    rows = _build(vault, state, entries, only_labels=True)
    return {path: row["tags"] for path, row in rows.items()}


def _decision(request: Decide, view: dict[str, Any], state: State, keys: list[str]) -> None:
    if request.outcome == "undo" and any(h["id"] == request.id for h in view["history"]):
        del state.reviews[request.id]
        return
    if request.outcome == "current":
        for i, note in enumerate(view["notes"]):
            if note["stale"] == request.id:
                state.reviews[request.id] = Review(
                    note=keys[i], outcome="current", day=date.today()
                )
                return
    if request.outcome in ("accept", "reject"):
        for proposal in view["suggestions"]:
            if proposal["id"] == request.id:
                state.reviews[request.id] = Review(
                    note=keys[proposal["index"]],
                    outcome=request.outcome,
                    day=date.today(),
                    tags=proposal["tags"],
                    folder=proposal["folder"],
                )
                return
    raise MemoryFormatError("That suggestion is no longer available. Refresh and try again.")


def handle(vault: Vault, action: str, body: dict[str, Any]) -> dict[str, Any]:
    try:
        if action == "view" and not body:
            project_files.refresh(vault)
            return _build(vault, _load(vault), _entries(vault))
        request: Configure | Decide | organize_tools.Operation
        if action == "settings":
            request = Configure.model_validate(body)
        elif action == "decision":
            request = Decide.model_validate(body)
        elif action == "tools":
            request = organize_tools.Operation.model_validate(body)
        else:
            raise MemoryFormatError("Unknown organization request.")
        with vault.write_lock():
            state = _load(vault)
            entries = _entries(vault)
            view = _build(vault, state, entries)
            if request.expected != view["expected"]:
                raise MemoryFormatError("Notes or settings changed. Refresh before saving.")
            keys = [_key(e.note.path, e.note.markdown) for e in entries]
            if isinstance(request, Configure):
                state.settings = request.settings
            elif isinstance(request, organize_tools.Operation):
                identities = [_key(e.note.path, e.note.metadata.id) for e in entries]
                organize_tools.apply(
                    state, request, view, keys, identities, _key(state.settings.model_dump_json())
                )
            else:
                prior = state.reviews.get(request.id)
                _decision(request, view, state, keys)
                if request.outcome == "accept" and state.reviews[request.id].folder:
                    review = state.reviews[request.id]
                    entry = entries[keys.index(review.note)]
                    identity = _key(entry.note.path, entry.note.metadata.id)
                    review.prior_placement = state.placements.pop(identity, "")
                elif request.outcome == "undo" and prior and prior.prior_placement:
                    entry = entries[keys.index(prior.note)]
                    identity = _key(entry.note.path, entry.note.metadata.id)
                    state.placements.setdefault(identity, prior.prior_placement)
            active = set(keys)
            state.reviews = {k: r for k, r in state.reviews.items() if r.note in active}
            result = _build(vault, state, entries)
            _save(vault, state)
            project_files.sync_locked(vault, result)
            return result
    except ValidationError as error:
        problem = error.errors(include_input=False)[0]
        field = " ".join(str(k) for k in problem["loc"])
        raise MemoryFormatError(f"Check {field}. {problem['msg']}") from error
    except OSError as error:
        raise MemoryFormatError("Could not access local organization settings or notes.") from error
