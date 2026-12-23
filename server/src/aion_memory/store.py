"""File-backed vault. Every operation sees the latest edits on disk."""

import logging
import os
import re
import stat
import tempfile
from collections.abc import Iterator
from datetime import date
from functools import cached_property
from pathlib import Path
from typing import TYPE_CHECKING
from uuid import uuid4

from filelock import FileLock

from .notes import (
    DEVICE,
    FOLDERS,
    INVALID,
    Hit,
    Importance,
    Kind,
    MemoryFormatError,
    Metadata,
    Note,
    Summary,
    decode,
    encode,
    stem_for,
    tag_name,
)

if TYPE_CHECKING:
    from .knowledge import Entry

LOG = logging.getLogger(__name__)
KINDS = {folder: kind for kind, folder in FOLDERS.items()}


def _validate_entry(path: Path, *, directory: bool = False) -> os.stat_result:
    """Reject symlinks, Windows junctions, hard-linked files and special files."""
    info = path.lstat()
    surrogate = getattr(info, "st_reparse_tag", 0) & 0x20000000
    correct_type = stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode)
    if not correct_type or surrogate or (not directory and info.st_nlink > 1):
        raise MemoryFormatError(
            f"Not a plain vault {'folder' if directory else 'file'}: {path.name}"
        )
    return info


def _rank(note: Note, query: str, terms: list[str]) -> tuple[int, str] | None:
    title = note.title.casefold()
    tags = {t.casefold() for t in note.metadata.tags}
    text = note.markdown.casefold()
    body = note.content.casefold()
    score = 0
    for term in terms:
        if term not in title and term not in text and term not in tags:
            return None
        score += 12 * (term in title) + 8 * (term in tags)
        score += min(6, body.count(term)) + 1
    if query:
        score += 30 * (query == title) + 8 * (query in title) + 5 * (query in body)

    # Center a bounded excerpt on a body match, or surface matching metadata instead.
    source = note.content
    if terms and not any(t in body for t in terms):
        source = note.title + " · " + note.markdown.split("\n---", 1)[0].removeprefix("---\n")
    line = " ".join(source.split())
    folded = line.casefold()
    index = folded.find(query) if query else 0
    if index < 0:
        index = min((folded.index(t) for t in terms if t in folded), default=0)
    start = max(0, index - 65)
    snippet = ("…" if start else "") + line[start : start + 210].strip()
    return score, snippet + ("…" if len(line) > start + 210 else "")


class Vault:
    def __init__(self, root: Path) -> None:
        self.root = root.expanduser().resolve(strict=True)
        if not self.root.is_dir():
            raise ValueError("OBSIDIAN_VAULT_PATH must point to a directory.")
        self._writer = FileLock(str(self.root / ".aion.lock"), timeout=10)
        for kind in FOLDERS:
            self._folder(kind)

    @classmethod
    def from_env(cls) -> "Vault":
        value = os.environ.get("OBSIDIAN_VAULT_PATH")
        if not value or not value.strip():
            raise ValueError("Set OBSIDIAN_VAULT_PATH to your existing Obsidian vault directory.")
        return cls(Path(value))

    def _folder(self, kind: Kind) -> Path:
        if kind not in FOLDERS:
            raise MemoryFormatError("Unknown memory type.")
        path = self.root / FOLDERS[kind]
        path.mkdir(exist_ok=True)
        _validate_entry(path, directory=True)
        if path.resolve().parent != self.root:
            raise MemoryFormatError("Memory folder is outside the vault.")
        return path

    def _path(self, relative: str, *, allow_new: bool = False) -> tuple[Path, Kind]:
        # Accept precisely one managed folder and a direct Markdown child.
        parts = relative.split("/")
        if (
            len(parts) != 2
            or parts[0] not in KINDS
            or not parts[1].endswith(".md")
            or not parts[1][:-3].strip(" .")
            or parts[1].startswith((".", " "))
            or INVALID.search(parts[1])
            or DEVICE.match(parts[1])
        ):
            raise MemoryFormatError(
                "Expected a relative memory path like 03_Entities/Night Atlas.md."
            )
        kind = KINDS[parts[0]]
        folder = self._folder(kind)
        target = folder / parts[1]
        try:
            _validate_entry(target)
        except FileNotFoundError:
            if not allow_new:
                raise MemoryFormatError(f"Memory not found: {relative}") from None
        if target.resolve().parent != folder:
            raise MemoryFormatError("Memory path is outside its folder.")
        return target, kind

    def read_memory(self, path: str) -> Note:
        target, kind = self._path(path)
        try:
            text = target.read_text(encoding="utf-8-sig")
        except UnicodeDecodeError as exc:
            raise MemoryFormatError(f"Memory must be UTF-8: {path}") from exc
        return decode(path, text, kind)

    def write_lock(self) -> FileLock:
        lock = self.root / ".aion.lock"
        try:
            _validate_entry(lock)
        except FileNotFoundError:
            pass
        return self._writer

    def save_memory(
        self,
        title: str,
        content: str,
        type: Kind,
        importance: Importance,
        tags: list[str],
        links: list[str],
    ) -> Summary:
        folder = self._folder(type)
        filename = stem_for(title) + ".md"
        with self.write_lock():
            matches = [p.name for p in folder.iterdir() if p.name.casefold() == filename.casefold()]
            if len(matches) > 1:
                raise MemoryFormatError(
                    "Multiple files differ only in case. Rename one before saving."
                )
            relative = f"{folder.name}/{matches[0] if matches else filename}"
            target, _ = self._path(relative, allow_new=True)
            previous = self.read_memory(relative) if target.exists() else None
            today = date.today()
            meta = Metadata(
                id=previous.metadata.id if previous else str(uuid4()),
                type=type,
                created=previous.metadata.created if previous else today,
                # Distinct date objects avoid a YAML alias and a spurious first revision.
                updated=today.replace(),
                importance=importance,
                tags=tags,
            )
            text = encode(meta, content, links)
            if not previous or text != previous.markdown:
                self._replace(relative, text, previous)
            return Summary(path=relative, title=target.stem, metadata=meta)

    def _replace(self, relative: str, text: str, previous: Note | None) -> None:
        from . import history, project_files

        target, _ = self._path(relative, allow_new=True)
        fd, name = tempfile.mkstemp(dir=target.parent, prefix=".aion-", suffix=".tmp")
        temp = Path(name)
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as output:
                output.write(text)
                output.flush()
                os.fsync(output.fileno())
            if history.enabled(self):
                # Keep the existing concurrent edit check immediately before replacement.
                history.before_replace(self, previous, temp.stat().st_size)
            self._path(relative, allow_new=True)
            if previous:
                if self.read_memory(relative).markdown != previous.markdown:
                    raise MemoryFormatError(
                        "The note changed while saving. Read it again and retry."
                    )
            elif target.exists():
                raise MemoryFormatError(
                    "The note was created while saving. Read it before retrying."
                )
            os.replace(temp, target)
            project_files.sync_locked(self)
        finally:
            temp.unlink(missing_ok=True)

    @cached_property
    def _discovery(self) -> dict[str, "Entry"]:
        return {}

    def _directories(self, kind: Kind | None = None) -> Iterator[Path]:
        kinds = [kind] if kind is not None else list(FOLDERS)
        for current in kinds:
            yield self._folder(current)

    def _scan(self, kind: Kind | None = None) -> Iterator[tuple[Note, int]]:
        for folder in self._directories(kind):
            for entry in folder.glob("*.md"):
                if entry.name.startswith("."):
                    continue
                path = f"{folder.name}/{entry.name}"
                try:
                    note = self.read_memory(path)
                    if kind is None or note.metadata.type == kind:
                        yield note, entry.stat().st_mtime_ns
                except (MemoryFormatError, OSError) as exc:
                    LOG.warning("Skipping unreadable memory %s (%s)", path, exc.__class__.__name__)

    def list_recent_memories(self, limit: int = 10) -> list[Summary]:
        if not 1 <= limit <= 100:
            raise MemoryFormatError("limit must be between 1 and 100.")
        ordered = sorted(self._scan(), key=lambda item: (-item[1], item[0].path))
        return [
            Summary(path=n.path, title=n.title, metadata=n.metadata) for n, _ in ordered[:limit]
        ]

    def search_memories(
        self, query: str, type: Kind | None = None, tag: str | None = None
    ) -> list[Hit]:
        from .knowledge import Scope, _snapshot

        phrase = query.strip().casefold()
        terms = list(dict.fromkeys(re.findall(r"\w+", phrase)))
        if not terms and phrase:
            terms = [phrase]
        ranked: list[tuple[Hit, int]] = []
        wanted = tag_name(tag) if tag is not None else None
        for entry in _snapshot(self, Scope(type=type, tag=wanted)):
            note, mtime = entry.note, entry.mtime
            match = _rank(note, phrase, terms)
            if match is not None:
                score, snippet = match
                hit = Hit(
                    path=note.path,
                    title=note.title,
                    metadata=note.metadata,
                    score=score,
                    snippet=snippet,
                )
                ranked.append((hit, mtime))
        ranked.sort(key=lambda item: (-item[0].score, -item[1], item[0].path))
        return [hit for hit, _ in ranked]
