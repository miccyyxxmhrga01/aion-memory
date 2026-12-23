"""Read-only discovery over one live vault. No private import or history index."""

from __future__ import annotations

import logging
import math
import re
from collections import Counter, defaultdict
from collections.abc import Iterator
from dataclasses import dataclass, replace
from datetime import date, datetime
from typing import Any, Literal, Self

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from . import embeddings
from .graph import memory_nodes
from .notes import HEADER, Kind, MemoryFormatError, Note, tag_name
from .shared import OVERVIEWS, SharedVault, note_details
from .store import Vault, _validate_entry

LOG = logging.getLogger(__name__)


class Scope(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    type: Kind | None = None
    project: str | None = Field(default=None, min_length=1, max_length=160)
    assistant: str | None = Field(default=None, min_length=1, max_length=60)
    tag: str | None = None
    since: date | None = Field(default=None, description="Inclusive local modification date")
    until: date | None = Field(default=None, description="Inclusive local modification date")

    @field_validator("tag")
    @classmethod
    def normalize_tag(cls, tag: str | None) -> str | None:
        return tag_name(tag) if tag is not None else None

    @model_validator(mode="after")
    def check_range(self) -> Self:
        if self.since and self.until and self.since > self.until:
            raise ValueError("The start date must precede or equal the end date.")
        return self


_FIRST = re.compile(
    r"^(?:when (?:did (?:i|we|you) first (?:mention|raise|discuss|talk about|write about)"
    r"|was (.+?) first (?:mentioned|discussed|raised))|"
    r"(?:(?:show|find) (?:me )?)?(?:the )?(?:first|earliest) mention of)\s*(.*?)\??$",
    re.I,
)


class Question(Scope):
    query: str = Field(min_length=1, max_length=512)
    limit: int = Field(default=5, ge=1, le=25, strict=True)
    mode: Literal["hybrid", "keyword"] = "hybrid"
    order: Literal["relevance", "first"] = "relevance"

    @model_validator(mode="after")
    def detect_first(self) -> Self:
        match = _FIRST.match(self.query)
        if match and (match[1] or match[2]):
            self.order = "first"
            self.query = (match[1] or match[2]).strip()
        return self


class Related(BaseModel):
    model_config = ConfigDict(extra="forbid")
    path: str = Field(min_length=1, max_length=512)
    limit: int = Field(default=8, ge=1, le=50, strict=True)


@dataclass(frozen=True)
class Entry:
    note: Note
    title: str
    author: str | None
    project: str | None
    mtime: int

    @property
    def day(self) -> date:
        return datetime.fromtimestamp(self.mtime / 1e9).date()


def _entries(vault: Vault) -> list[Entry]:
    """Reuse parsed notes only after checking the file and its current text.

    Editors can preserve both file size and mtime. A timestamp alone is insufficient.
    Each scan publishes its own bounded index. Removed files disappear on that scan.
    """
    mode = "shared" if isinstance(vault, SharedVault) else "standalone"
    previous = vault._discovery
    current: dict[str, Entry] = {}
    entries: list[Entry] = []
    remaining = 16 * 1024 * 1024
    for folder in vault._directories():
        for file in folder.glob("*.md"):
            if file.name.startswith("."):
                continue
            path = f"{folder.name}/{file.name}"
            try:
                stat = _validate_entry(file)
                item = previous.get(path)
                if (
                    item is None
                    or item.mtime != stat.st_mtime_ns
                    or file.read_text(encoding="utf-8-sig") != item.note.markdown
                ):
                    note = vault.read_memory(path)
                    title, author, _, project = note_details(note, mode)
                    item = Entry(note, title, author, project, stat.st_mtime_ns)
            except (MemoryFormatError, OSError, UnicodeError):
                LOG.warning("Skipping unreadable memory %s", path)
                continue
            entries.append(item)
            if stat.st_size <= remaining and len(current) < 10_000:
                current[path] = item
                remaining -= stat.st_size
    vault._discovery = current
    return sorted(entries, key=lambda x: (-x.mtime, x.note.path))


def _snapshot(vault: Vault, scope: Scope) -> list[Entry]:
    from .organize import active_tags

    entries = _entries(vault)
    labels = active_tags(vault, entries)
    result = []
    for item in entries:
        note = item.note
        tags = labels.get(note.path, note.metadata.tags)
        if (
            (scope.type and note.metadata.type != scope.type)
            or (scope.project and (item.project or "").casefold() != scope.project.casefold())
            or (scope.assistant and (item.author or "").casefold() != scope.assistant.casefold())
            or (scope.tag and scope.tag not in tags)
            or (scope.since and item.day < scope.since)
            or (scope.until and item.day > scope.until)
        ):
            continue
        if tags != note.metadata.tags:
            meta = note.metadata.model_copy(update={"tags": tags})
            item = replace(item, note=note.model_copy(update={"metadata": meta}))
        result.append(item)
    return result


_STOP = frozenset(
    "a an and are as at be been by can could did do does for from had has have how i in is it "
    "me my of on or our should that the these this to was we were what when where which who why "
    "will with would you your show find tell about".split()
)
_GENERIC = frozenset(
    "related project auto-memory milestone setup decision outputs high active decisions outcome "
    "next step open questions none checks files artifacts changed".split()
)


def _words(text: str) -> set[str]:
    return set(re.findall(r"[^\W_]+", text.casefold())) - _STOP


def _topics(item: Entry) -> set[str]:
    tokens = _words(item.title + " " + item.note.content[:1600]) - _GENERIC
    return {t for t in tokens if 3 <= len(t) <= 36 and t.isalpha()}


@dataclass(frozen=True)
class Passage:
    item: Entry
    line: int
    text: str

    def cite(self) -> dict[str, object]:
        return {
            "path": self.item.note.path,
            "title": self.item.title,
            "line": self.line,
            "excerpt": self.text,
            "project": self.item.project,
            "assistant": self.item.author,
            "modified": self.item.day.isoformat(),
            "date": self.item.note.metadata.created.isoformat(),
            "basis": "Note created",
        }


def _chunks(text: str) -> Iterator[str]:
    """Keep normal words intact and repeat a little context across long lines."""
    start = 0
    while len(text) - start > 400:
        end = start + 400
        if text[end].isalnum():
            boundary = end
            while boundary > start and text[boundary - 1].isalnum():
                boundary -= 1
            if boundary > start:
                end = boundary
        if chunk := text[start:end].strip():
            yield chunk
        # Only overlap full words when the first window was sufficiently large.
        context = re.search(r"\s+(?=\S)", text[end - 64 : end]) if end - start > 128 else None
        start = end - 64 + context.end() if context else end
    if tail := text[start:].strip():
        yield tail


def _passages(item: Entry) -> Iterator[Passage]:
    # Keep line numbers tied to the saved Markdown, including its frontmatter.
    raw = item.note.markdown
    match = HEADER.match(raw)
    offset = match.end() if match else 0
    first = raw.count("\n", 0, offset) + 1
    for number, value in enumerate(raw[offset:].split("\n"), first):
        text = value.strip()
        if (
            not text
            or text.startswith(("#", "[Source · line "))
            or re.fullmatch(r"- \[\[.*\]\]", text)
        ):
            continue
        for chunk in _chunks(text):
            yield Passage(item, number, chunk)


def _context_matches(terms: set[str], texts: list[str], vectors: list[float]) -> set[int]:
    """Look for independent supporting words in borderline short queries.

    A lone literal match can be an unrelated sense of a word. Conversely, several
    related words can support a paraphrase whose sentence vector is fairly weak.
    Batch the distinct tokens so repeated passages do not repeat model calls.
    """
    context: dict[int, set[str]] = {}
    ceiling = 0.35 if len(terms) == 1 else 0.5
    for i, score in enumerate(vectors):
        if 0.25 <= score < ceiling:
            words = _words(texts[i]) - terms - _GENERIC
            if words:
                context[i] = words
    if not context:
        return set()
    tokens = sorted({word for group in context.values() for word in group})
    strengths: dict[str, float] = {}
    for term in sorted(terms):
        scores = embeddings.similarities(term, tokens)
        if scores is not None:
            for word, score in zip(tokens, scores, strict=True):
                strengths[word] = max(score, strengths.get(word, 0.0))
    if len(terms) == 1:
        # A close word variant can be diluted by a long sentence.
        variants = {word for word, score in strengths.items() if score >= 0.75}
        return {i for i, words in context.items() if words & variants}
    related = {word for word, score in strengths.items() if score >= 0.35}
    supporting = {word for word, score in strengths.items() if score >= 0.25}
    return {
        i
        for i, words in context.items()
        if len(words & related) >= 2 or (vectors[i] >= 0.35 and words & supporting)
    }


def rank_texts(
    request: Question, texts: list[str], labels: list[set[str]], weights: dict[str, float]
) -> tuple[str, list[tuple[int, float, float]]]:
    """Use the same admission and scoring rules for a batch of notes or original passages."""
    query = request.query.casefold()
    terms = set(weights)
    vectors = embeddings.similarities(query, texts) if request.mode == "hybrid" else None
    supported: set[int] = set()
    if vectors is not None and len(terms) <= 2:
        supported = _context_matches(terms, texts, vectors)
    total = sum(weights.values())
    ranked = []
    for i, text in enumerate(texts):
        body = _words(text)
        overlap = terms & (body | labels[i])
        coverage = sum(weights[t] for t in sorted(overlap)) / total
        cosine = max(0.0, min(1.0, vectors[i])) if vectors is not None else 0.0
        partial = vectors is not None and len(terms) == 2 and len(overlap) == 1
        if partial and cosine < 0.5 and i not in supported:
            continue
        if coverage < 0.35 and cosine < 0.35 and i not in supported:
            continue
        # A title or a project label alone is not evidence of a first mention.
        if request.order == "first" and not (terms & body) and cosine < 0.35 and i not in supported:
            continue
        score = coverage + 0.35 * len(terms & body) / len(terms) + 0.8 * cosine
        if query in text.casefold():
            score += 0.4
        ranked.append((i, round(score, 5), round(cosine, 5)))
    return ("hybrid" if vectors is not None else "keyword"), ranked


def ordered(rows: list[dict[str, Any]], request: Question) -> list[dict[str, Any]]:
    # A day-only note cannot resolve a tie with a timestamp on the same day.
    rows.sort(key=lambda row: -row["score"])
    if request.order == "first":
        rows.sort(key=lambda row: row["date"] or "9999-12-31")
    return rows[: request.limit]


def ask(
    vault: Vault,
    request: Question,
    *,
    allowed: set[str] | None = None,
    include_archive: bool = False,
    period: tuple[date | None, date | None] = (None, None),
) -> dict[str, object]:
    """Rank passages with traceable sources. Only the local dashboard can opt into originals."""
    terms = _words(request.query)
    if not terms:
        raise MemoryFormatError("Include a topic or keyword in the question.")
    entries = _snapshot(vault, request)
    if allowed is not None:
        entries = [entry for entry in entries if entry.note.path in allowed]
    passages = [p for entry in entries for p in _passages(entry)]
    frequency: Counter[str] = Counter()
    labels: dict[str, set[str]] = {}
    for entry in entries:
        label = " ".join([entry.title, entry.project or "", *entry.note.metadata.tags])
        labels[entry.note.path] = _words(label)
        frequency.update(terms & (_words(entry.note.content) | labels[entry.note.path]))
    weights = {t: 1 + math.log((len(entries) + 1) / (frequency[t] + 1)) for t in terms}
    mode, matches = rank_texts(
        request, [p.text for p in passages], [labels[p.item.note.path] for p in passages], weights
    )
    winners: dict[str, dict[str, Any]] = {}
    for index, score, cosine in matches:
        p = passages[index]
        path = p.item.note.path
        if path not in winners or (request.order != "first" and score > winners[path]["score"]):
            winners[path] = {**p.cite(), "score": score, "similarity": cosine}
    rows = list(winners.values())
    if include_archive:
        from .originals import find

        rows.extend(find(vault, request, weights, period))
    results = ordered(rows, request)
    return {
        "mode": mode,
        "order": request.order,
        "status": "sources_found" if results else "no_evidence",
        "answer": "\n".join(f"[{n}] {r['excerpt']}" for n, r in enumerate(results, 1)) or None,
        "sources": results,
    }


def related(vault: Vault, request: Related) -> dict[str, object]:
    """Never turn a suggested connection into a Markdown edge."""
    entries = _snapshot(vault, Scope())
    by_path = {e.note.path: e for e in entries}
    source = by_path.get(request.path)
    if source is None:
        raise MemoryFormatError("Memory not found: select a current note.")
    nodes = memory_nodes(
        [(e.note, e.title) for e in entries],
        vault.root.name,
        OVERVIEWS if isinstance(vault, SharedVault) else set(),
    )
    links = {n["path"]: n["links"] for n in nodes}
    outgoing = links[source.note.path]
    incoming = sorted(path for path, targets in links.items() if source.note.path in targets)
    known = {source.note.path, *outgoing, *incoming}
    candidates = [e for e in entries if e.note.path not in known]
    text = [e.title + " " + e.note.content[:1200] for e in (source, *candidates)]
    similarities = embeddings.similarities(text[0], text[1:])
    tags = set(source.note.metadata.tags) - _GENERIC
    topics = _topics(source)
    scores: list[tuple[float, str, list[str]]] = []
    for i, entry in enumerate(candidates):
        score = 0.0
        reasons = []
        if source.project and source.project.casefold() == (entry.project or "").casefold():
            score += 0.6
            reasons.append("same_project")
        if shared := tags.intersection(entry.note.metadata.tags):
            score += min(0.6, 0.3 * len(shared))
            reasons.append("shared_tags")
        words = _topics(entry)
        if len(topics & words) >= 2:
            score += len(topics & words) / len(topics | words)
            reasons.append("shared_terms")
        if similarities is not None and similarities[i] >= 0.4:
            score += similarities[i]
            reasons.append("similar_meaning")
        if reasons:
            scores.append((score, entry.note.path, reasons))
    scores.sort(key=lambda row: (-row[0], row[1]))
    return {
        "outgoing": outgoing,
        "backlinks": incoming,
        "suggestions": [
            {
                "path": path,
                "title": by_path[path].title,
                "score": round(score, 5),
                "reasons": reasons,
            }
            for score, path, reasons in scores[: request.limit]
        ],
    }


def _brief(entries: list[Entry]) -> list[dict[str, object]]:
    """Take the latest handoff as a unit, so a resolved next step cannot resurface."""
    for entry in entries:
        if entry.note.metadata.type != "episodic":
            continue
        sections = [
            passage.cite()
            for passage in _passages(entry)
            if re.match(r"^\*\*(Outcome|Decisions?|Next step|Open questions)\*\*", passage.text)
        ]
        if sections:
            return sections
    return [p.cite() for entry in entries[:3] for p in list(_passages(entry))[:1]]


def insights(vault: Vault, filters: Scope) -> dict[str, object]:
    """Compute current project briefs, topic groups and last-edit counts across all notes."""
    entries = _snapshot(vault, filters)
    projects: dict[str, list[Entry]] = defaultdict(list)
    topics: dict[str, list[str]] = defaultdict(list)
    tags: Counter[str] = Counter()
    authors: Counter[str] = Counter()
    days: Counter[str] = Counter()
    for entry in entries:
        if entry.project:
            projects[entry.project.casefold()].append(entry)
        tags.update(entry.note.metadata.tags)
        authors[entry.author or "Unknown"] += 1
        days[entry.day.isoformat()] += 1
        for word in sorted(_topics(entry)):
            topics[word].append(entry.note.path)

    groups = sorted(topics.items(), key=lambda pair: (-len(pair[1]), pair[0]))
    return {
        "total": len(entries),
        "last_edits_by_day": dict(sorted(days.items())),
        "authors": dict(authors.most_common()),
        "tags": dict(tags.most_common()),
        "projects": [
            {
                "project": group[0].project,
                "count": len(group),
                "latest": group[0].day.isoformat(),
                "summary": _brief(group),
                "paths": [e.note.path for e in group],
            }
            for group in projects.values()
        ],
        "topics": [
            {"topic": word, "count": len(paths), "paths": paths}
            for word, paths in groups
            if 2 <= len(paths) <= max(2, len(entries) * 0.65)
        ][:30],
    }
