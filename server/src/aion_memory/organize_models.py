"""Local classifiers. Only model weights can outlive a request."""

from __future__ import annotations

import math
import re
from collections import Counter, defaultdict
from dataclasses import dataclass, field

from . import embeddings
from .knowledge import _GENERIC, _STOP, Entry, _topics

_SKIP = _GENERIC | {
    "auto-memory",
    "preference",
    "correction",
    "lesson",
    "session",
    "handoff",
    "import",
    "imported",
    "reviewed-import",
    "idea",
    "belief",
    "core",
    "entity",
    "episodic",
    "project",
    "next",
    "notes",
    "memory",
    "note",
}


@dataclass
class Matches:
    # For each note, predict at most one new tag from a tagged neighbor.
    neighbors: dict[int, tuple[int, str, float]] = field(default_factory=dict)
    keywords: dict[int, tuple[str, int]] = field(default_factory=dict)
    scores: dict[str, list[float]] = field(default_factory=dict)
    threshold: float = 0.24
    available: bool = True


def terms(entry: Entry) -> set[str]:
    return _topics(entry) - _SKIP


def topic_tags(entry: Entry) -> list[str]:
    return [t for t in entry.note.metadata.tags if t not in _SKIP]


def _tokens(text: str) -> Counter[str]:
    return Counter(
        t
        for t in re.findall(r"[^\W_]+", text.casefold())
        if 2 <= len(t) < 48 and not t.isdigit() and t not in _SKIP and t not in _STOP
    )


def _weights(bag: Counter[str], frequencies: Counter[str], count: int) -> dict[str, float]:
    weights = {
        word: (1 + math.log(n)) * (1 + math.log((count + 1) / (1 + frequencies[word])))
        for word, n in bag.items()
    }
    length = math.sqrt(sum(v * v for v in weights.values())) or 1
    return {word: weight / length for word, weight in weights.items()}


def classify(
    entries: list[Entry], queries: list[str], model: str, *, suggest: bool = True
) -> Matches:
    """Cosine nearest-neighbor transfer and example-based semantic rule matching."""
    if model == "rules":
        return Matches()
    texts = [f"{item.title} {item.note.content[:1600]}" for item in entries]
    labels = [topic_tags(item) for item in entries]
    result = Matches()

    def predict(i: int, candidates: list[tuple[int, float]]) -> None:
        # A light overlap in unrelated prose is insufficient for tag transfer.
        best = max(0.38, result.threshold)
        for j, score in candidates:
            if j == i or score <= best:
                continue
            tag = next((tag for tag in labels[j] if tag not in labels[i] and len(tag) <= 64), None)
            if tag:
                result.neighbors[i] = j, tag, round(score, 3)
                best = score

    if model == "potion":
        try:
            engine = embeddings._model()
            if engine is None:
                return Matches(available=False)
            result.threshold = 0.55
            if texts:
                matrix = engine.encode(texts)
                for query in queries:
                    result.scores[query] = (matrix @ engine.encode(query)).tolist()
                # Bound temporary memory by processing one row at a time.
                if suggest and any(labels):
                    for i, row in enumerate(matrix):
                        scores = matrix @ row
                        candidates = [
                            (int(j), float(scores[j])) for j in (scores > 0.65).nonzero()[0]
                        ]
                        predict(i, candidates)
            return result
        except (ImportError, OSError, RuntimeError, ValueError):
            return Matches(available=False)

    bags = [_tokens(text) for text in texts]
    frequency: Counter[str] = Counter()
    for bag in bags:
        frequency.update(bag.keys())
    vectors = [_weights(bag, frequency, len(texts)) for bag in bags]
    index: dict[str, list[tuple[int, float]]] = defaultdict(list)
    for i, vector in enumerate(vectors):
        for word, weight in vector.items():
            index[word].append((i, weight))

    def nearest(vector: dict[str, float]) -> dict[int, float]:
        scores: dict[int, float] = defaultdict(float)
        for term, weight in vector.items():
            for j, value in index[term]:
                scores[j] += weight * value
        return scores

    for query in queries:
        matches = nearest(_weights(_tokens(query), frequency, len(texts)))
        result.scores[query] = [matches.get(i, 0) for i in range(len(texts))]
    if not suggest:
        return result
    tagged = any(labels)
    for i, vector in enumerate(vectors):
        if tagged:
            predict(i, list(nearest(vector).items()))
        if not labels[i] and i not in result.neighbors:
            # Cold start for vaults containing only system tags. Prefer recurring
            # title terms over a single occurrence buried in the body.
            words = terms(entries[i]) & _tokens(entries[i].title).keys()
            recurrent = [w for w in words if 2 <= frequency[w] <= max(2, len(entries) * 0.65)]
            if recurrent:
                keyword = max(recurrent, key=lambda w: (vector.get(w, 0.0), w))
                result.keywords[i] = keyword, frequency[keyword]
    return result
