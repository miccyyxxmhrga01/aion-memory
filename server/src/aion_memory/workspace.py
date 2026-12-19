"""One explicitly named UTF-8 file per turn, outside the memory store."""

import hashlib
import os
import tempfile
from pathlib import Path

from filelock import FileLock

from .notes import DEVICE, INVALID
from .store import _validate_entry

LIMIT = 48 * 1024
TEXT_EXTENSIONS = {
    ".txt",
    ".md",
    ".csv",
    ".json",
    ".py",
    ".js",
    ".jsx",
    ".ts",
    ".tsx",
    ".css",
    ".html",
    ".xml",
    ".yaml",
    ".yml",
    ".toml",
    ".rs",
    ".go",
    ".sql",
    ".java",
    ".c",
    ".cpp",
    ".h",
    ".cs",
    ".vue",
    ".svelte",
    ".svg",
}


def workspace_root() -> Path:
    configured = os.environ.get("AION_WORKSPACE")
    root = Path(configured) if configured else Path.home() / "Aion-Work"
    if not root.is_absolute() or root == Path(root.anchor) or ".." in root.parts:
        raise ValueError("AION_WORKSPACE must name an absolute project directory.")
    if not configured:
        root.mkdir(exist_ok=True)
    _validate_entry(root, directory=True)
    return root.resolve(strict=True)


def checked_text(value: str) -> bytes:
    data = value.encode("utf-8")
    if b"\0" in data or not value.strip() or len(data) > LIMIT:
        raise ValueError("Expected nonempty UTF-8 text up to 48 KiB.")
    return data


class Target:
    def __init__(self, name: str, vault: Path):
        parts = name.split("/")
        if (
            any(
                not part
                or part.startswith(".")
                or part != part.strip(" .")
                or INVALID.search(part)
                or DEVICE.match(part)
                or "~" in part
                for part in parts
            )
            or Path(name).suffix.lower() not in TEXT_EXTENSIONS
        ):
            raise ValueError("Use a relative source or text file path with forward slashes.")
        self.root = workspace_root()
        self.name = name
        self.path = self.root.joinpath(*parts)
        if self.path.is_relative_to(vault.resolve()):
            raise ValueError("Memory files cannot be delegated.")
        self.before = self.read()

    def read(self) -> bytes | None:
        _validate_entry(self.root, directory=True)
        parent = self.root
        for part in self.name.split("/")[:-1]:
            parent /= part
            _validate_entry(parent, directory=True)
        try:
            _validate_entry(self.path)
        except FileNotFoundError:
            return None
        with self.path.open("rb") as stream:
            raw = stream.read(LIMIT + 1)
        if b"\0" in raw or len(raw) > LIMIT:
            raise ValueError("Only UTF-8 text files up to 48 KiB are supported.")
        raw.decode("utf-8")
        return raw

    def apply(self, content: str) -> str:
        original = self.before or b""
        if b"\r\n" in original and b"\n" not in original.replace(b"\r\n", b""):
            content = content.replace("\r\n", "\n").replace("\n", "\r\n")
        data = checked_text(content)
        # Share the lock across independent Aion server processes. Never hold it
        # while waiting for a model. Reject stale replies instead of retrying.
        key = hashlib.sha256(os.path.normcase(str(self.path)).encode()).hexdigest()
        lock = Path(tempfile.gettempdir()) / f"aion-edit-{key}.lock"
        with FileLock(str(lock), timeout=5):
            if self.read() != self.before:
                raise ValueError("File changed during delegation. No edit applied.")
            if data == self.before:
                return "unchanged"
            stream = tempfile.NamedTemporaryFile(dir=self.path.parent, delete=False)
            staged = Path(stream.name)
            try:
                with stream:
                    stream.write(data)
                if self.before is None:
                    os.link(staged, self.path)
                    return "created"
                staged.chmod(self.path.stat().st_mode)
                if self.read() != self.before:
                    raise ValueError("File changed during delegation. No edit applied.")
                staged.replace(self.path)
                return "updated"
            finally:
                staged.unlink(missing_ok=True)
