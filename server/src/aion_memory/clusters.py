"""Deterministic topic groups for the anatomical map. No changes to notes or links."""

from __future__ import annotations

from collections import Counter, defaultdict
from typing import Any

from . import embeddings, knowledge
from .organize_models import _tokens, _weights, topic_tags
from .store import Vault


def groups(vault: Vault) -> dict[str, Any]:
    notes = sorted(knowledge._snapshot(vault, knowledge.Scope()), key=lambda e: e.note.path)
    texts = [f"{e.title} {e.note.content[:1200]}" for e in notes]
    bags = [_tokens(text) for text in texts]
    frequency: Counter[str] = Counter()
    for bag in bags:
        frequency.update(bag.keys())
    vectors = [_weights(bag, frequency, len(notes)) for bag in bags]
    tags = [set(topic_tags(entry)) for entry in notes]
    matrix = None
    try:
        model = embeddings._model()
        if model is not None and texts:
            matrix = model.encode(texts)
    except (ImportError, ValueError, OSError, RuntimeError):
        pass

    # Compare against stable representatives instead of chaining unrelated endpoints.
    # Keep the lexical index even when the optional embedding model is installed.
    representatives: list[int] = []
    members: dict[int, list[int]] = {}
    by_word: dict[str, list[int]] = defaultdict(list)
    for i, vector in enumerate(vectors):
        scores: dict[int, float] = defaultdict(float)
        for token, weight in vector.items():
            for j in by_word[token]:
                scores[j] += weight * vectors[j][token]
        for tag in tags[i]:
            for j in by_word["#" + tag]:
                scores[j] += 0.42
        if matrix is not None and representatives:
            # Bound dense comparison memory on very large vaults.
            for start in range(0, len(representatives), 256):
                subset = representatives[start : start + 256]
                similarities = matrix[subset] @ matrix[i]
                for k in (similarities >= 0.48).nonzero()[0]:
                    j = subset[int(k)]
                    scores[j] = max(scores[j], float(similarities[k]) - 0.08)
        leader, score = max(scores.items(), key=lambda pair: pair[1], default=(i, 0.0))
        if score < 0.4:
            representatives.append(i)
            members[i] = [i]
            for word in vector:
                by_word[word].append(i)
            for tag in sorted(tags[i]):
                by_word["#" + tag].append(i)
        else:
            members[leader].append(i)

    result = []
    for group in members.values():
        if len(group) < 2:
            continue
        common: Counter[str] = Counter()
        for i in group:
            common.update(sorted(bags[i]))
            common.update(sorted(tags[i]))
        label = max(common, key=lambda w: (common[w], -frequency[w]), default="")
        if not label or common[label] < 2:
            label = notes[group[0]].title
        result.append({"label": label, "paths": [notes[i].note.path for i in group]})
    return {
        "mode": "hybrid" if matrix is not None else "keyword",
        "groups": sorted(result, key=lambda g: -len(g["paths"])),
    }
