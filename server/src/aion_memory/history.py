"""Opt-in pre-edit snapshots for managed notes. Never scan or link this store."""

from __future__ import annotations

import hashlib
import os
import tempfile
from datetime import UTC, datetime
from pathlib import Path
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, TypeAdapter, ValidationError

from .notes import MemoryFormatError, Note
from .store import Vault, _validate_entry

MAX_VERSIONS = 20
MAX_BYTES = 4 * 1024 * 1024


class Request(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)

    action: Literal["list", "read", "restore", "forget"]
    path: str
    revision: str | None = Field(default=None, pattern=r"^[0-9a-f]{64}$")
    expected: str | None = Field(default=None, pattern=r"^[0-9a-f]{64}$")


def _digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class _Version(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)

    saved_at: datetime
    markdown: str

    @property
    def revision(self) -> str:
        return _digest(self.model_dump_json().encode())


_versions = TypeAdapter(list[_Version])


def _folder(vault: Vault, *, create: bool = False) -> Path:
    # All storage components are derived locally, never accepted from a request.
    base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local" / "share")
    if not base.is_absolute() or base.drive.startswith("\\\\"):
        raise MemoryFormatError("History requires a local data directory.")
    folder = base.resolve()
    if (folder / "Aion" / "history").is_relative_to(vault.root):
        raise MemoryFormatError("History must be outside the vault.")
    if create:
        folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    for part in ("Aion", "history"):
        folder /= part
        if create:
            folder.mkdir(mode=0o700, exist_ok=True)
        try:
            _validate_entry(folder, directory=True)
        except FileNotFoundError:
            if create:
                raise
    return folder


def _setting(vault: Vault, *, create: bool = False) -> Path:
    vault_key = _digest(os.path.normcase(vault.root).encode())
    return _folder(vault, create=create) / (vault_key + ".setting")


def enabled(vault: Vault) -> bool:
    """Re-read on each write so other processes see a desktop change immediately."""
    path = _setting(vault)
    try:
        _validate_entry(path)
    except FileNotFoundError:
        return os.environ.get("AION_HISTORY") == "1"
    # Damaged settings must never fall back to an enabling environment variable.
    with path.open("rb") as stream:
        return stream.read(4) == b"on\n"


def _write(path: Path, data: bytes) -> None:
    fd, name = tempfile.mkstemp(dir=path.parent, prefix=".history-")
    try:
        with os.fdopen(fd, "wb") as output:
            output.write(data)
            output.flush()
            os.fsync(output.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def set_enabled(vault: Vault, value: bool) -> None:
    with vault.write_lock():
        path = _setting(vault, create=True)
        try:
            _validate_entry(path)
        except FileNotFoundError:
            pass
        _write(path, b"on\n" if value else b"off\n")


def _archive(vault: Vault, note: Note, *, create: bool = False) -> Path:
    key = "\0".join(
        (
            os.path.normcase(vault.root),
            os.path.normcase(note.path),
            note.metadata.id,
            note.metadata.type,
        )
    )
    return _folder(vault, create=create) / (_digest(key.encode()) + ".history")


def _load(path: Path) -> list[_Version]:
    try:
        _validate_entry(path)
    except FileNotFoundError:
        return []
    # A local checksum catches damage and archives swapped between notes or vaults.
    # This is not an authentication scheme against someone with account access.
    error = "Damaged note history. The current note has not been replaced."
    if path.stat().st_size > 6 * MAX_BYTES + 8192:
        raise MemoryFormatError(error)
    checksum, _, raw = path.read_bytes().partition(b"\n")
    if checksum != _digest(path.stem.encode() + raw).encode():
        raise MemoryFormatError(error)
    try:
        versions = _versions.validate_json(raw)
    except ValidationError as exc:
        raise MemoryFormatError(error) from exc
    if len(versions) > MAX_VERSIONS or sum(len(v.markdown.encode()) for v in versions) > MAX_BYTES:
        raise MemoryFormatError(error)
    return versions


def before_replace(vault: Vault, previous: Note | None, new_size: int) -> None:
    """Persist before replacing Markdown, under the caller's existing vault lock."""
    # A restore also backs up the outgoing note. Don't accept a new version
    # which would silently break the very next restore.
    remaining = MAX_BYTES - (len(previous.markdown.encode()) if previous else 0)
    if remaining < 0 or new_size > MAX_BYTES:
        raise MemoryFormatError("This note exceeds the 4 MiB history limit. Edit cancelled.")
    if previous is None:
        return
    path = _archive(vault, previous, create=True)
    versions = _load(path)
    if versions and previous.markdown == versions[0].markdown:
        return  # Retrying a note save after a failed filesystem replacement.
    keep = [_Version(saved_at=datetime.now(UTC), markdown=previous.markdown)]
    for version in versions[: MAX_VERSIONS - 1]:
        remaining -= len(version.markdown.encode())
        if remaining < 0:
            break
        keep.append(version)
    raw = _versions.dump_json(keep)
    _write(path, _digest(path.stem.encode() + raw).encode() + b"\n" + raw)


def _listing(path: Path, note: Note, versions: list[_Version], session: str) -> dict[str, Any]:
    # Invalidate confirmation after any change to the note *or* the history list.
    items = [
        {
            "revision": v.revision,
            "saved_at": v.saved_at.isoformat(),
            "bytes": len(v.markdown.encode()),
        }
        for v in versions
    ]
    guard = path.stem + _digest(note.markdown.encode()) + "".join(str(v["revision"]) for v in items)
    return {"enabled": True, "expected": _digest((session + guard).encode()), "versions": items}


def handle(vault: Vault, data: dict[str, Any], *, session: str = "") -> dict[str, Any]:
    """Desktop-only operations. Requests can only address a current, managed note."""
    request = Request.model_validate(data)
    vault._path(request.path)  # Exclude shared overview files, even on reads.
    with vault.write_lock():
        if not enabled(vault):
            if request.action == "list":
                return {"enabled": False, "versions": []}
            raise MemoryFormatError("Note history is disabled.")
        current = vault.read_memory(request.path)
        path = _archive(vault, current)
        versions = _load(path)
        result = _listing(path, current, versions, session)
        if request.action == "list":
            return result
        if request.action in ("restore", "forget") and request.expected != result["expected"]:
            raise MemoryFormatError("List the current note history before confirming this change.")
        if request.action == "forget":
            if request.revision is not None:
                raise MemoryFormatError("Forget clears the entire note history. Omit revision.")
            path.unlink(missing_ok=True)
            return _listing(path, current, [], session)
        selected = next((v for v in versions if v.revision == request.revision), None)
        if selected is None:
            raise MemoryFormatError("Unknown note revision.")
        if request.action == "read":
            return {"revision": selected.revision, "markdown": selected.markdown}
        if current.markdown != selected.markdown:
            # _replace also saves the current state, making restore reversible.
            vault._replace(current.path, selected.markdown, current)
        return _listing(path, vault.read_memory(current.path), _load(path), session)
