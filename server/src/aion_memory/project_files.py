"""Publish cited project summaries outside the indexed memory folders."""

from __future__ import annotations

import hashlib
import logging
import os
import re
import tempfile
from pathlib import Path
from typing import Any

from filelock import Timeout

from .notes import INVALID, MemoryFormatError
from .store import Vault, _validate_entry

LOG = logging.getLogger(__name__)
FOLDER = "Aion Projects"
_MANAGED = re.compile(r".+ - [0-9a-f]{12}\.md\Z")


def _filename(title: str) -> str:
    # A project is an arbitrary property, never a path. Bound the UTF-8 and Windows lengths.
    key = title.casefold()
    safe = " ".join(INVALID.sub(" ", key).split()).encode()[:64].decode(errors="ignore")
    return f"Project {safe.strip(' .')} - {hashlib.sha256(key.encode()).hexdigest()[:12]}.md"


def _stamp(name: str, body: bytes) -> bytes:
    digest = hashlib.sha256(name.encode() + b"\0" + body).hexdigest()
    return f"<!-- Aion project v1 {digest} -->\n".encode()


def _plain(text: str) -> str:
    # Quotes are evidence, not executable embeds, links or markup.
    return re.sub(r"([\\<>\[\]\x60|])", r"\\\1", " ".join(text.splitlines()))


def _render(page: dict[str, Any], data: dict[str, Any]) -> bytes:
    lines = [
        "# " + _plain(page["title"]),
        "",
        "> Aion updates this file from the linked notes. Edit the sources to keep it in sync.",
    ]
    for section in page["sections"]:
        lines.extend(["", "## " + section["label"], ""])
        for ref in section["refs"]:
            quote = data["quotes"][ref]
            note = data["notes"][quote["index"]]
            text = _plain(quote["text"]) + ("…" if quote["truncated"] else "")
            link = f"[[{note['path'].removesuffix('.md')}|{note['title']}]]"
            lines.append(f"- {text} — {link} · line {quote['line']}")
    return ("\n".join(lines) + "\n").encode()


def _read(target: Path) -> bytes | None:
    try:
        _validate_entry(target)
        return target.read_bytes()
    except FileNotFoundError:
        return None


def _publish(target: Path, body: bytes | None) -> None:
    original = _read(target)
    if original is not None:
        header, _, previous = original.partition(b"\n")
        if header + b"\n" != _stamp(target.name, previous):
            # A personal edit or an unrelated file owns this path now.
            return
        if previous == body:
            return
    if body is None:
        if original is not None and _read(target) == original:
            target.unlink()
        return
    fd, name = tempfile.mkstemp(prefix=".aion-", suffix=".tmp", dir=target.parent)
    temp = Path(name)
    try:
        with os.fdopen(fd, "wb") as output:
            output.write(_stamp(target.name, body) + body)
            output.flush()
            os.fsync(output.fileno())
        _validate_entry(target.parent, directory=True)
        if _read(target) == original:
            os.replace(temp, target)
    finally:
        temp.unlink(missing_ok=True)


def sync_locked(vault: Vault, view: dict[str, Any] | None = None) -> None:
    """Run under the vault writer lock. A derived file failure cannot undo a note save."""
    from . import organize

    try:
        data = view if view is not None else organize.project_view(vault)
        folder = vault.root / FOLDER
        desired = {_filename(page["title"]): page for page in data["projects"]}
        if desired:
            folder.mkdir(exist_ok=True)
        elif not folder.exists():
            return
        _validate_entry(folder, directory=True)
        if folder.resolve().parent != vault.root:
            raise MemoryFormatError("Invalid project folder.")
        names = set(desired)
        names.update(p.name for p in folder.iterdir() if _MANAGED.fullmatch(p.name))
        for name in sorted(names):
            try:
                body = _render(desired[name], data) if name in desired else None
                _publish(folder / name, body)
            except (MemoryFormatError, OSError):
                LOG.warning("Could not update a generated project file.")
    except (MemoryFormatError, OSError):
        LOG.warning("Project files could not be refreshed. Will retry on the next refresh.")


def refresh(vault: Vault) -> None:
    """Catch external Markdown edits during dashboard refreshes, without blocking a writer."""
    try:
        with vault.write_lock().acquire(timeout=0):
            sync_locked(vault)
    except (Timeout, MemoryFormatError, OSError):
        LOG.debug("Deferring project refresh while the vault is busy or read-only.")
