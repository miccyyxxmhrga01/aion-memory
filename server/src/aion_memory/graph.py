"""Resolve Obsidian references against the notes already scanned for the dashboard."""

from __future__ import annotations

import posixpath
import re
from collections.abc import Iterator
from typing import TypedDict
from unicodedata import normalize
from urllib.parse import unquote

from .notes import Note

_FENCE = re.compile(r"^\s*(`{3,}|~{3,})")
_REFERENCE = re.compile(
    r"<!--[\s\S]*?-->|%%[\s\S]*?%%|(?P<ticks>`+).*?(?P=ticks)"
    r"|(?<!\\)\[\[(?P<wiki>[^\[\]\n]+)\]\]"
    r'|(?<!\\)\[[^\[\]\n]*\]\(\s*(?:<(?P<angle>[^>\n]+)>|(?P<url>[^)\n]+))\)',
)


def _targets(body: str) -> Iterator[str]:
    # Code samples and comments can contain valid-looking links.
    lines = []
    fence = ""
    for line in body.splitlines():
        if fence:
            if line.strip().startswith(fence) and not line.strip().strip(fence[0]):
                fence = ""
        elif opening := _FENCE.match(line):
            fence = opening[1]
        else:
            lines.append(line)
    for match in _REFERENCE.finditer("\n".join(lines)):
        if wiki := match["wiki"]:
            yield wiki.partition("|")[0].rstrip("\\")
        elif url := match["angle"] or match["url"]:
            yield re.sub(r"""\s+["'].*["']$""", "", url.strip()).partition("?")[0]


def _key(name: str) -> str:
    return normalize("NFC", name.strip()).casefold().removesuffix(".md")


class MemoryNode(TypedDict):
    path: str
    title: str
    links: list[str]


def memory_nodes(
    entries: list[tuple[Note, str]], root_name: str, excluded: set[str]
) -> list[MemoryNode]:
    """Return directed links only within this snapshot. Never open a link target."""
    paths = {_key(note.path): note.path for note, _ in entries}
    titles: dict[str, str | None] = {}
    short: dict[str, str | None] = {}
    for note, display in entries:
        for index, name in ((titles, note.title), (short, display)):
            key = _key(name)
            index[key] = note.path if key not in index else None
    for overview in excluded:
        titles[_key(overview)] = None

    def resolve(source: str, target: str) -> str | None:
        name = _key(unquote(target.partition("#")[0]).replace("\\", "/"))
        if not name or ":" in name or name.startswith("//"):
            return None
        if "/" not in name:
            return titles.get(name, short.get(name))
        if name.startswith(("./", "../")):
            name = posixpath.join(posixpath.dirname(_key(source)), name)
        name = posixpath.normpath(name.lstrip("/")).removeprefix(_key(root_name) + "/")
        return paths.get(name)

    nodes: list[MemoryNode] = []
    for note, display in entries:
        links = {
            path
            for target in _targets(note.content)
            if (path := resolve(note.path, target)) and path != note.path
        }
        nodes.append({"path": note.path, "title": display or note.title, "links": sorted(links)})
    return nodes
