"""The six-field memory format, Windows-safe naming and Obsidian links."""

import hashlib
import re
import unicodedata
from datetime import date
from pathlib import PureWindowsPath
from typing import Literal, Self

import yaml
from pydantic import BaseModel, ConfigDict, Field, ValidationError, field_validator, model_validator

Kind = Literal["core", "episodic", "entity"]
Importance = Literal["low", "medium", "high"]
FOLDERS: dict[Kind, str] = {
    "core": "01_Core_Memory",
    "episodic": "02_Episodic_Logs",
    "entity": "03_Entities",
}
INVALID = re.compile(r'[\x00-\x1f\x7f<>:"/\\|?*#\[\]^]')
DEVICE = re.compile(
    r"^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³]|conin\$|conout\$)(?:\s*\.|$)", re.I
)
HEADER = re.compile(r"\A---[ \t]*\n(.*?)^---[ \t]*(?:\n|\Z)", re.M | re.S)


class MemoryFormatError(ValueError):
    """An invalid memory request that may be reported to a client."""


def tag_name(value: str) -> str:
    tag = value.strip().removeprefix("#").lower()
    if tag.isdecimal() or not re.fullmatch(r"[\w-]+(?:/[\w-]+)*", tag):
        raise MemoryFormatError("Tags must be Obsidian tags, e.g. 'project' or 'work/design'.")
    return tag


class Metadata(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True)
    id: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9_-]*$")
    type: Kind
    created: date
    updated: date
    importance: Importance
    tags: list[str]

    @field_validator("tags")
    @classmethod
    def normalize_tags(cls, tags: list[str]) -> list[str]:
        return list(dict.fromkeys(tag_name(tag) for tag in tags))

    @model_validator(mode="after")
    def check_dates(self) -> Self:
        if self.updated < self.created:
            raise ValueError("updated must not precede created")
        return self


class Summary(BaseModel):
    path: str
    title: str
    metadata: Metadata


class Note(Summary):
    content: str
    markdown: str


class Hit(Summary):
    score: int
    snippet: str


def stem_for(title: str) -> str:
    """Make the same title address the same file, even after sanitization."""
    raw = unicodedata.normalize("NFKC", title).strip()
    if (
        not raw
        or PureWindowsPath(raw).drive
        or raw.startswith(("/", "\\"))
        or ".." in re.split(r"[/\\]", raw)
        or any(ch in raw for ch in "\r\n\x00")
    ):
        raise MemoryFormatError("Use a note title, not an absolute or parent path.")
    safe = re.sub(r"\s+", " ", INVALID.sub(" ", raw)).strip(" .")
    if not safe or not any(ch.isalnum() for ch in safe):
        raise MemoryFormatError("The title must contain a letter or number.")
    if DEVICE.match(safe):
        safe = "_" + safe
    if safe != raw or len(safe.encode("utf-8")) > 120:
        # Disambiguate lossy names. The returned title is safe to submit again.
        safe = safe.encode("utf-8")[:109].decode("utf-8", errors="ignore").rstrip(" .")
        safe += "-" + hashlib.sha256(raw.encode()).hexdigest()[:10]
    return safe


def link_target(value: str) -> str:
    """Allow a title or an exact, vault-relative managed note path."""
    value = value.strip()
    if value.startswith("[[") and value.endswith("]]"):
        value = value[2:-2].strip()
    if not value or any(ch in value for ch in "\r\n\x00[]|"):
        raise MemoryFormatError("Links must be note names or memory paths without aliases.")
    value = value.removesuffix(".md")
    if "/" in value or "\\" in value:
        parts = value.split("/")
        if (
            len(parts) != 2
            or parts[0] not in FOLDERS.values()
            or INVALID.search(parts[1])
            or parts[1].strip(" .") != parts[1]
            or not parts[1]
            or DEVICE.match(parts[1])
        ):
            raise MemoryFormatError("Use a memory path such as 03_Entities/Night Atlas.md.")
        return value
    return stem_for(value)


def encode(metadata: Metadata, content: str, links: list[str]) -> str:
    body = content.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not body or "\x00" in body or body.startswith("---\n"):
        raise MemoryFormatError("Supply a non-empty Markdown body without YAML frontmatter.")
    existing = {match.casefold() for match in re.findall(r"\[\[([^|\]#]+)", body)}
    extra: list[str] = []
    for raw in links:
        target = link_target(raw)
        if target.casefold() not in existing:
            extra.append(f"- [[{target}]]")
            existing.add(target.casefold())
    if extra:
        body += "\n\n## Related\n\n" + "\n".join(extra)
    header = yaml.safe_dump(metadata.model_dump(), allow_unicode=True, sort_keys=False)
    return f"---\n{header}---\n\n{body}\n"


def decode(path: str, text: str, expected: Kind) -> Note:
    match = HEADER.match(text)
    if not match:
        raise MemoryFormatError(f"Missing YAML frontmatter in {path}.")
    try:
        metadata = Metadata.model_validate(yaml.safe_load(match[1]))
    except (yaml.YAMLError, ValidationError, RecursionError) as exc:
        raise MemoryFormatError(f"Invalid memory schema in {path}.") from exc
    if metadata.type != expected:
        raise MemoryFormatError(f"The type in {path} does not match its folder.")
    return Note(
        path=path,
        title=path.split("/")[-1][:-3],
        metadata=metadata,
        content=text[match.end() :].strip(),
        markdown=text,
    )
