"""Aion's existing shared folder, kept separate from the example vault format."""

import hashlib
import logging
import re
from collections.abc import Iterator
from datetime import date, datetime
from pathlib import Path
from typing import Any
from uuid import NAMESPACE_URL, uuid4, uuid5

import yaml
from filelock import FileLock
from pydantic import ValidationError

from .notes import (
    DEVICE,
    HEADER,
    INVALID,
    Importance,
    Kind,
    MemoryFormatError,
    Metadata,
    Note,
    Summary,
    encode,
    stem_for,
)
from .store import Vault, _validate_entry

ASSISTANTS = ("Claude", "Codex", "Antigravity", "ChatGPT", "Gemini")
WRITERS = (*ASSISTANTS, "Import")
OVERVIEWS = {
    "Memory Index.md",
    "Projects.md",
    "About Me.md",
    "Decisions & Lessons.md",
    "Mistakes & Corrections.md",
    "Rules & Instructions.md",
    "Session History.md",
}
PREFIX = re.compile(rf"^\d{{4}}-\d\d-\d\d(?: \d{{6}})? - (?:{'|'.join(WRITERS)}) - ")
PREFIX_ASSISTANT = re.compile(
    rf"^\d{{4}}-\d\d-\d\d(?: \d{{6}})? - ({'|'.join(WRITERS)}) - "
)
LOG = logging.getLogger(__name__)


def _split(text: str) -> tuple[dict[str, Any], str]:
    header = HEADER.match(text)
    if not header:
        if text.startswith("---\n"):
            raise MemoryFormatError("Incomplete frontmatter.")
        return {}, text.strip()
    try:
        data = yaml.safe_load(header[1]) or {}
    except (yaml.YAMLError, RecursionError) as exc:
        raise MemoryFormatError("Invalid frontmatter.") from exc
    if not isinstance(data, dict) or not all(isinstance(k, str) for k in data):
        raise MemoryFormatError("Expected a mapping of properties.")
    return data, text[header.end() :].strip()


def note_details(note: Note, mode: str) -> tuple[str, str | None, str | None, str | None]:
    try:
        normalized_md = note.markdown.replace("\r\n", "\n").replace("\r", "\n")
        fields, _ = _split(normalized_md)
    except MemoryFormatError:
        fields = {}
    raw_assistant = fields.get("assistant")
    assistant = (
        raw_assistant.strip()
        if isinstance(raw_assistant, str) and raw_assistant.strip()
        else None
    )
    if assistant is None and mode == "shared":
        match = PREFIX_ASSISTANT.match(note.title)
        if match:
            assistant = match.group(1)
    raw_updated_by = fields.get("updated_by")
    updated_by = (
        raw_updated_by.strip()
        if isinstance(raw_updated_by, str) and raw_updated_by.strip()
        else None
    )
    raw_project = fields.get("project")
    project = (
        raw_project.strip()
        if isinstance(raw_project, str) and raw_project.strip()
        else None
    )
    display_title = PREFIX.sub("", note.title) if mode == "shared" else note.title
    return display_title, assistant, updated_by, project


class SharedVault(Vault):
    """Read the shared index and legacy notes without rewriting or importing them."""

    def __init__(self, root: Path, assistant: str):
        if assistant not in WRITERS:
            raise ValueError(f"AION_ASSISTANT must be one of: {', '.join(ASSISTANTS)}.")
        self.assistant = assistant
        _validate_entry(root, directory=True)
        self.root = root.resolve(strict=True)
        _validate_entry(self.root / "Memory Index.md")
        for name in ("Memories", "Sessions"):
            self._directory(name)
        self._writer = FileLock(str(self.root / ".aion.lock"), timeout=10)

    def write_lock(self) -> FileLock:
        """Use one reentrant lock for the duplicate check and the eventual save."""
        try:
            _validate_entry(self.root / ".aion.lock")
        except FileNotFoundError:
            pass
        return self._writer

    def _directory(self, name: str) -> Path:
        if name not in ("Memories", "Sessions"):
            raise MemoryFormatError("Unknown shared directory.")
        folder = self.root / name
        _validate_entry(folder, directory=True)
        if folder.resolve().parent != self.root:
            raise MemoryFormatError("Invalid shared folder.")
        return folder

    def _path(self, relative: str, *, allow_new: bool = False) -> tuple[Path, Kind]:
        parts = relative.split("/")
        if (
            len(parts) != 2
            or parts[0] not in ("Memories", "Sessions")
            or not parts[1].endswith(".md")
            or not parts[1][:-3].strip(" .")
            or parts[1].startswith((".", " "))
            or DEVICE.match(parts[1])
            or INVALID.search(parts[1])
        ):
            raise MemoryFormatError("Use a relative memory path in Memories/ or Sessions/.")
        directory = self._directory(parts[0])
        file = directory / parts[1]
        try:
            _validate_entry(file)
        except FileNotFoundError:
            if not allow_new:
                raise MemoryFormatError("The shared note does not exist.") from None
        if file.resolve().parent != directory:
            raise MemoryFormatError("Invalid shared note.")
        return file, "episodic" if parts[0] == "Sessions" else "core"

    def read_memory(self, path: str) -> Note:
        if path in OVERVIEWS:
            file, default = self.root / path, "core"
            _validate_entry(file)
        else:
            file, default = self._path(path)
        try:
            raw = file.read_text(encoding="utf-8-sig")
            fields, body = _split(raw)
            day = datetime.fromtimestamp(file.stat().st_mtime).date()
            created = fields.get("created", fields.get("date", day))
            meta = Metadata.model_validate(
                {
                    "id": fields.get("id", str(uuid5(NAMESPACE_URL, "aion:" + path))),
                    "type": fields.get("type", default),
                    "created": created,
                    "updated": fields.get("updated", created),
                    "importance": fields.get("importance", "medium"),
                    "tags": fields.get("tags") or [],
                }
            )
        except (UnicodeError, ValidationError) as exc:
            raise MemoryFormatError("Check the note's UTF-8 encoding and properties.") from exc
        if (meta.type == "episodic") != (default == "episodic"):
            raise MemoryFormatError("The note type does not match the shared folder.")
        return Note(path=path, title=file.stem, metadata=meta, content=body, markdown=raw)

    def _scan(self, kind: Kind | None = None) -> Iterator[tuple[Note, int]]:
        for folder in ("Memories", "Sessions"):
            if kind and (kind == "episodic") != (folder == "Sessions"):
                continue
            for file in self._directory(folder).glob("*.md"):
                try:
                    note = self.read_memory(f"{folder}/{file.name}")
                    if not kind or note.metadata.type == kind:
                        yield note, file.stat().st_mtime_ns
                except (MemoryFormatError, OSError):
                    LOG.warning("Skipped unreadable shared note %s.", file.name)

    def _link(self, value: str) -> str:
        name = value.strip().removeprefix("[[").removesuffix("]]").removesuffix(".md")
        if name + ".md" in OVERVIEWS:
            return name
        if "/" in name:
            return self._path(name + ".md")[0].stem
        if not name or INVALID.search(name) or name.strip(" .") != name:
            raise MemoryFormatError("Link an existing shared note by title or relative path.")
        hits = [
            n.title
            for n, _ in self._scan()
            if name.casefold() in (n.title.casefold(), PREFIX.sub("", n.title).casefold())
        ]
        if len(hits) != 1:
            raise MemoryFormatError("Provide the exact path of one existing shared note.")
        return hits[0]

    def save_memory(
        self,
        title: str,
        content: str,
        type: Kind,
        importance: Importance,
        tags: list[str],
        links: list[str],
        project: str | None = None,
        *,
        expected: str | None = None,
    ) -> Summary:
        folder = self._directory("Sessions" if type == "episodic" else "Memories")
        with self.write_lock():
            now = datetime.now()
            today = now.date()
            exact = [p for p in folder.glob("*.md") if p.stem.casefold() == title.casefold()]
            topic = stem_for(PREFIX.sub("", title))
            # Leave room for a timestamp and the longest assistant name on Windows.
            budget = min(96, 210 - len(str(folder).encode("utf-16-le")) // 2)
            if budget < 20:
                raise MemoryFormatError("The shared folder path is too long.")
            if len(topic.encode()) > budget:
                digest = hashlib.sha256(topic.encode()).hexdigest()[:10]
                prefix = topic.encode()[: budget - 11].decode(errors="ignore").rstrip(" .")
                topic = f"{prefix}-{digest}"
            matches = exact or [
                p
                for p in folder.glob("*.md")
                if PREFIX.sub("", p.stem).casefold() == topic.casefold()
                and (type != "episodic" or p.name.startswith(f"{today} - {self.assistant} - "))
            ]
            if len(matches) > 1:
                raise MemoryFormatError("Ambiguous title. Read and use the exact filename stem.")
            stamp = now.strftime("%Y-%m-%d" if type == "episodic" else "%Y-%m-%d %H%M%S")
            stem = matches[0].stem if matches else f"{stamp} - {self.assistant} - {topic}"
            path = f"{folder.name}/{stem}.md"
            self._path(path, allow_new=True)
            previous = self.read_memory(path) if matches else None
            # An automatic creation must never replace an existing note, even
            # when two distinct inputs become the same Windows-safe filename.
            if expected is not None and (
                bool(expected) != (previous is not None)
                or (previous is not None and previous.markdown != expected)
            ):
                raise MemoryFormatError("The target changed. Read the matching note first.")
            if previous and previous.metadata.type != type:
                raise MemoryFormatError("A different note type already uses that title.")
            prior = _split(previous.markdown)[0] if previous else {}
            meta = Metadata(
                id=previous.metadata.id if previous else str(uuid4()),
                type=type,
                created=previous.metadata.created if previous else today,
                updated=today,
                importance=importance,
                tags=tags,
            )
            # Use the same body validation as the starter. Shared paths may be longer
            # than an ordinary title, so preserve their exact stems in wikilinks.
            _, body = _split(encode(meta, content, []))
            if not body.startswith("# "):
                body = f"# {topic}\n\n{body}"
            existing = {s.casefold() for s in re.findall(r"\[\[([^|\]#]+)", body)}
            additions = []
            for link in links:
                target = self._link(link)
                if target.casefold() not in existing:
                    additions.append(f"- [[{target}]]")
                    existing.add(target.casefold())
            if additions:
                body += "\n\n## Related\n\n" + "\n".join(additions)
            header = {**prior, **meta.model_dump()}
            header.setdefault("date", meta.created)
            # Write explicit ISO dates instead of YAML aliases in Obsidian Properties.
            for key in ("created", "updated", "date"):
                if isinstance(header[key], date):
                    header[key] = date.fromisoformat(header[key].isoformat()[:10])
            header.setdefault("assistant", self.assistant)
            if header["assistant"] != self.assistant or "updated_by" in prior:
                header["updated_by"] = self.assistant
            if project and project.strip():
                header["project"] = project.strip()
            properties = yaml.safe_dump(header, allow_unicode=True, sort_keys=False)
            text = f"---\n{properties}---\n\n{body}\n"
            if not previous or previous.markdown != text:
                self._replace(path, text, previous)
            return Summary(path=path, title=stem, metadata=meta)
