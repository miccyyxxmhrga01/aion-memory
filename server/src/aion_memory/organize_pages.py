"""Build living pages from exact, line-addressable Markdown excerpts."""

from __future__ import annotations

import re
from collections import defaultdict
from typing import Any

from .knowledge import Entry
from .notes import HEADER
from .organize_models import terms

_HANDOFF = re.compile(r"^\*\*(Outcome|Decisions?|Next steps?|Open questions)\*\*", re.I)
_IDEA = re.compile(
    r"^(?:idea|proposal|hypothesis)\b|^(?:what if|we could|i propose|let's try)\b", re.I
)
_BELIEF = re.compile(
    r"^(?:belief|principle|conviction)\b|^(?:i|we) (?:believe|think|value)\b", re.I
)


def _lines(item: Entry, index: int, labels: list[str]) -> list[dict[str, Any]]:
    """Ignore fenced code, links-only sections and frontmatter. Keep line numbers intact."""
    raw = item.note.markdown
    header = HEADER.match(raw)
    offset = header.end() if header else 0
    first = raw.count("\n", 0, offset) + 1
    tags = set(labels)
    default = (
        "Ideas" if tags & {"idea", "ideas"} else "Beliefs" if tags & {"belief", "beliefs"} else ""
    )
    section = ""
    fence = ""
    result: list[dict[str, Any]] = []
    heading: dict[str, Any] | None = None
    for number, value in enumerate(raw[offset:].split("\n"), first):
        text = value.strip()
        if fence:
            if text.startswith(fence):
                fence = ""
            continue
        if text.startswith(("```", "~~~")):
            fence = text[:3]
            continue
        if not text or re.fullmatch(r"(?:- )?\[\[.*\]\]", text):
            continue
        citation: dict[str, Any] = {
            "index": index,
            "line": number,
            "text": text[:400],
            "truncated": len(text) > 400,
        }
        if re.match(r"^#{1,6}\s", text):
            heading = heading or citation
            name = text.lstrip("# ").casefold().rstrip(":")
            section = (
                "Ideas"
                if name in {"ideas", "idea", "proposals"}
                else "Beliefs"
                if name in {"beliefs", "belief", "principles"}
                else ""
            )
            continue
        lead = text.lstrip("-*> ").replace("**", "")
        kind = (
            "Ideas"
            if _IDEA.match(lead)
            else "Beliefs"
            if _BELIEF.match(lead)
            else section or (default if not result else "")
        )
        if kind:
            citation["kind"] = kind
        result.append(citation)
    if result:
        return result
    if heading:
        return [heading]
    # A body consisting only of links or a code block still belongs in its folder.
    for number, value in enumerate(raw[offset:].split("\n"), first):
        text = value.strip()
        if text and not text.startswith(("```", "~~~")):
            return [
                {"index": index, "line": number, "text": text[:400], "truncated": len(text) > 400}
            ]
    return []


def pages(
    entries: list[Entry], notes: list[dict[str, Any]], *, projects_only: bool = False
) -> dict[str, Any]:
    """Pages reference a common quote table to avoid duplicating excerpts across hubs."""
    projects: dict[str, list[int]] = defaultdict(list)
    folders: dict[str, list[int]] = defaultdict(list)
    topics: dict[str, list[int]] = defaultdict(list)
    recurring: dict[str, list[int]] = defaultdict(list)
    ideas: dict[str, list[int]] = defaultdict(list)
    quotes: list[dict[str, Any]] = []
    sources: list[list[int]] = []
    mentions: dict[tuple[str, int], int] = {}
    if not projects_only:
        for i, entry in enumerate(entries):
            for term in sorted(terms(entry)):
                recurring[term].append(i)
    frequent = [
        term
        for term, members in sorted(recurring.items(), key=lambda pair: (-len(pair[1]), pair[0]))
        if 2 <= len(members) <= max(2, len(entries) * 0.65)
    ][:60]
    recurring_terms = set(frequent)
    for i, entry in enumerate(entries):
        group: list[int] = []
        if projects_only and not notes[i]["project"]:
            sources.append(group)
            continue
        for citation in _lines(entry, i, notes[i]["tags"]):
            # Link each recurring topic to a passage mentioning that word.
            words = recurring_terms.intersection(
                re.findall(r"[^\W_]+", citation["text"].casefold())
            )
            matched = [w for w in words if (w, i) not in mentions]
            include = not group or citation.get("kind") or _HANDOFF.match(citation["text"])
            if not include and not matched:
                continue
            ref = len(quotes)
            for word in matched:
                mentions[word, i] = ref
            kind = citation.pop("kind", "")
            if kind and not projects_only:
                ideas[kind].append(ref)
            if include:
                group.append(ref)
            quotes.append(citation)
        sources.append(group)
        note = notes[i]
        note["quote"] = group[0] if group else None
        if not group:
            continue
        if note["project"]:
            projects[note["project"].casefold()].append(i)
        if projects_only:
            continue
        folders[note["folder"]].append(i)
        for tag in note["tags"]:
            topics[tag].append(i)
        for term in recurring_terms.intersection(terms(entry)):
            if term not in note["tags"] and (
                (term, i) in mentions or term in entry.title.casefold()
            ):
                topics[term].append(i)

    def section(label: str, refs: list[int]) -> dict[str, Any]:
        return {"label": label, "refs": refs}

    def page(
        title: str, indices: list[int], *, project: bool = False, topic: bool = False
    ) -> dict[str, Any]:
        sections = []
        latest = []
        if project:
            for i in indices:
                if entries[i].note.metadata.type == "episodic":
                    latest = [r for r in sources[i] if _HANDOFF.match(quotes[r]["text"])]
                    if latest:
                        sections.append(section("Latest handoff", latest))
                        break
            decisions = [
                sources[i][0]
                for i in indices
                if "decision" in notes[i]["tags"] and sources[i][0] not in latest
            ]
            if decisions:
                sections.append(section("Decisions", decisions))
                latest = [*latest, *decisions]
        other = [
            mentions.get((title, i), sources[i][0]) if topic else sources[i][0]
            for i in indices
            if sources[i][0] not in latest
        ]
        if other:
            sections.append(section("Notes", other))
        return {"title": title, "count": len(indices), "sections": sections}

    return {
        "quotes": quotes,
        "projects": [
            page(notes[group[0]]["project"], group, project=True) for group in projects.values()
        ],
        "folders": [page(name, group) for name, group in sorted(folders.items())],
        "topics": [
            page(name, group, topic=True)
            for name, group in sorted(topics.items(), key=lambda pair: (-len(pair[1]), pair[0]))
        ],
        "ideas": [
            {
                "title": kind,
                "count": len({quotes[n]["index"] for n in refs}),
                "sections": [section("Recorded statements", refs)],
            }
            for kind, refs in sorted(ideas.items())
        ],
    }
