"""Review user-selected bytes locally. Only a separately confirmed fact can be saved."""

from __future__ import annotations

import base64
import json
import os
import re
import subprocess
import sys
from collections.abc import Iterator
from io import BytesIO
from typing import Any
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

from defusedxml.ElementTree import iterparse
from pydantic import BaseModel, ConfigDict, Field, ValidationError

from . import automatic
from .notes import MemoryFormatError
from .shared import SharedVault

MAX_BYTES = 4 * 1024 * 1024
MAX_XML = 8 * 1024 * 1024
MAX_CHARS = 120_000
MAX_ENTRIES = 200
DOCUMENTS = {"txt": "Text", "md": "Markdown", "pdf": "PDF", "docx": "DOCX"}
CHATS = ("ChatGPT", "Claude", "JSON")
SOURCES = set(DOCUMENTS.values()) | {
    f"{chat} · {role}" for chat in CHATS for role in ("user", "assistant", "other")
}


def _file(data: dict[str, Any]) -> tuple[str, bytes]:
    name, content = data.get("name"), data.get("content")
    if (
        data.keys() != {"name", "content"}
        or not isinstance(name, str)
        or not name.isprintable()
        or len(name) > 255
        or not re.fullmatch(r"[^/\\:]+[.](txt|md|pdf|docx|json)", name, re.I | re.ASCII)
    ):
        raise MemoryFormatError("Choose a TXT, MD, JSON, PDF or DOCX file.")
    if not isinstance(content, str) or not 0 < len(content) <= 4 * ((MAX_BYTES + 2) // 3):
        raise MemoryFormatError("Choose a nonempty file up to 4 MiB.")
    try:
        raw = base64.b64decode(content, validate=True)
    except ValueError:
        raise MemoryFormatError("Invalid file encoding.") from None
    if len(raw) > MAX_BYTES:
        raise MemoryFormatError("Choose a file up to 4 MiB.")
    return name.rsplit(".", 1)[1].lower(), raw


def _docx(raw: bytes) -> Iterator[str]:
    # Read only paragraph text from the main document. Never extract the
    # archive or resolve relationships, embedded objects, links or XML entities.
    word = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
    with ZipFile(BytesIO(raw)) as archive:
        xml = archive.getinfo("word/document.xml")
        if xml.file_size > MAX_XML or xml.compress_type not in (ZIP_DEFLATED, ZIP_STORED):
            raise MemoryFormatError("Choose a DOCX with up to 8 MiB of document XML.")
        with archive.open(xml) as stream:
            parts: list[str] = []
            for _, element in iterparse(stream, forbid_dtd=True):
                if element.tag == word + "t" and element.text:
                    parts.append(element.text)
                elif element.tag in (word + "tab", word + "br"):
                    parts.append(" ")
                elif element.tag == word + "p":
                    yield "".join(parts)
                    parts.clear()
                element.clear()


def _pdf_worker() -> None:
    """Parse one PDF over pipes. Never pass a filename or invoke external decoders."""
    from pypdf import PdfReader, apply_configuration

    with apply_configuration(
        jbig2dec_binary=None,
        maximum_declared_stream_length=MAX_BYTES,
        zlib_maximum_output_length=MAX_XML,
        stream_decoding_work_maximum_length=MAX_XML,
        stream_parsing_work_maximum_count=200_000,
        page_tree_maximum_entries=256,
        xform_maximum_invocations_per_extraction=100,
    ):
        raw = sys.stdin.buffer.read(MAX_BYTES + 1)
        if len(raw) > MAX_BYTES or not raw.startswith(b"%PDF-"):
            raise SystemExit(1)
        reader = PdfReader(BytesIO(raw), strict=True, xref_stream_maximum_entries=50_000)
        if reader.is_encrypted or len(reader.pages) > 40:
            raise SystemExit(1)
        # Keep the pipe bounded. The same preview limits as other text files
        # apply after the parent splits the text into paragraphs.
        remaining = MAX_BYTES
        for page in reader.pages:
            text = (page.extract_text().strip() + "\n\n").encode("utf-8")
            remaining -= len(text)
            if remaining < 0:
                raise SystemExit(1)
            sys.stdout.buffer.write(text)


def _pdf(raw: bytes) -> str:
    # A pathological file cannot keep the desktop worker busy indefinitely.
    # Parser diagnostics can include document text. Keep them out of app logs.
    result = subprocess.run(
        [sys.executable, "-I", "-B", "-m", "aion_memory.imports"],
        input=raw, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=10,
        creationflags=0x08000000 if os.name == "nt" else 0,
    )
    if result.returncode:
        raise MemoryFormatError("Choose an unencrypted PDF of up to 40 pages and 4 MiB of text.")
    return result.stdout.decode("utf-8")


def _chatgpt(chat: dict[str, Any]) -> Iterator[Any]:
    mapping = chat["mapping"]
    # If the export names an active branch, omit superseded replies.
    key = chat.get("current_node")
    if not key:
        for item in mapping.values():
            if isinstance(item, dict):
                yield item.get("message")
        return
    branch = []
    seen: set[str] = set()
    while key:
        if key in seen or not isinstance(mapping.get(key), dict):
            raise MemoryFormatError("Invalid conversation tree.")
        seen.add(key)
        node = mapping[key]
        branch.append(node.get("message"))
        key = node.get("parent")
    yield from reversed(branch)


def _messages(value: Any) -> Iterator[tuple[str, dict[str, Any]]]:
    for chat in value if isinstance(value, list) else [value]:
        if not isinstance(chat, dict):
            continue
        provider = "JSON"
        if isinstance(chat.get("mapping"), dict):
            provider = "ChatGPT"
            items = _chatgpt(chat)
        elif isinstance(chat.get("chat_messages"), list):
            provider = "Claude"
            items = iter(chat["chat_messages"])
        else:
            records = chat.get("messages", chat.get("contents", chat.get("conversations", [chat])))
            if not isinstance(records, list):
                continue
            items = iter(records)
        for message in items:
            if isinstance(message, dict):
                yield provider, message


def _chat(raw: bytes) -> Iterator[tuple[str, str, str]]:
    for provider, message in _messages(json.loads(raw.decode("utf-8-sig"))):
        if message.get("channel") == "analysis" or message.get("thought"):
            continue
        metadata = message.get("metadata")
        if isinstance(metadata, dict) and metadata.get("is_visually_hidden_from_conversation"):
            continue
        author = message.get("author", message)
        if not isinstance(author, dict):
            continue
        role = author.get("role") or message.get("sender") or message.get("from")
        if not isinstance(role, str):
            continue
        role = role.casefold()
        if role in {"user", "human"}:
            role = "user"
        elif role in {"assistant", "model", "gpt", "bot"}:
            role = "assistant"
        elif role in {"system", "developer", "tool", "function"}:
            continue
        else:
            role = "other"
        body = message.get("text") or message.get("content") or message.get("parts")
        if isinstance(body, dict):
            if body.get("content_type") not in (None, "text", "multimodal_text"):
                continue
            body = body.get("parts")
        if isinstance(body, list):
            texts = []
            for part in body:
                if (
                    isinstance(part, dict)
                    and not part.get("thought")
                    and part.get("type", "text") == "text"
                ):
                    part = part.get("text")
                if isinstance(part, str):
                    texts.append(part)
            body = "\n".join(texts)
        if body is None:
            body = message.get("value")
        if isinstance(body, str):
            yield role, f"{provider} · {role}", body


def _entries(fmt: str, raw: bytes) -> Iterator[tuple[str, str, str]]:
    if fmt == "json":
        yield from _chat(raw)
        return
    if fmt == "docx":
        paragraphs = _docx(raw)
    else:
        text = _pdf(raw) if fmt == "pdf" else raw.decode("utf-8-sig")
        paragraphs = iter(text.replace("\r\n", "\n").split("\n\n"))
    for paragraph in paragraphs:
        yield "document", DOCUMENTS[fmt], paragraph


def preview(data: dict[str, Any]) -> dict[str, Any]:
    """Return bounded display text only, with no vault access or server-side session."""
    fmt, raw = _file(data)
    entries: list[dict[str, str]] = []
    remaining = MAX_CHARS
    truncated = False
    try:
        for role, source, text in _entries(fmt, raw):
            text = text.strip()
            if not text:
                continue
            if not remaining or len(entries) == MAX_ENTRIES:
                truncated = True
                break
            if "\x00" in text:
                raise MemoryFormatError("Choose a text document.")
            text.encode("utf-8")  # Reject isolated surrogates from JSON escapes.
            truncated = len(text) > remaining
            entries.append({"role": role, "source": source, "text": text[:remaining]})
            remaining -= len(entries[-1]["text"])
            if truncated:
                break
    except MemoryFormatError:
        raise
    except Exception:
        # Decoder and parser errors can quote private file content.
        raise MemoryFormatError("Could not read the file. Check its format and encoding.") from None
    if not entries:
        raise MemoryFormatError("No readable text or supported chat messages found.")
    return {"format": fmt, "entries": entries, "truncated": truncated}


class _Approval(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True, str_strip_whitespace=True)
    approved: bool
    source: str
    title: str = Field(min_length=1, max_length=80)
    fact: str = Field(min_length=1, max_length=600)
    category: automatic.Category
    project: str | None = Field(default=None, max_length=80)


def promote(vault: SharedVault, data: dict[str, Any]) -> dict[str, Any]:
    """Create one approved fact. Never accept raw data, links or correction authority."""
    if not isinstance(vault, SharedVault):
        raise MemoryFormatError("Select the shared vault before saving a fact.")
    try:
        item = _Approval.model_validate(data)
    except ValidationError:
        raise MemoryFormatError("Check the title, category, project and single fact.") from None
    if not item.approved or item.source not in SOURCES or item.category == "milestone":
        raise MemoryFormatError("Review and approve a single fact from a supported source.")
    if any(
        not value.isprintable()
        or re.search(r"[A-Za-z]:[/\\]|\\\\|(?:^|\s)(?:[~.]|\.\.)?[/\\]\w", value)
        for value in (item.title, item.fact, item.project or "")
    ):
        raise MemoryFormatError("Use one plain line without private file paths.")
    candidate = automatic.Candidate(
        title=item.title, fact=item.fact, category=item.category, project=item.project or None
    )
    slug = item.source.lower().replace(" · ", "-")
    result = automatic.capture(
        SharedVault(vault.root, "Import"), candidate,
        extra_tags=("reviewed-import", f"source/{slug}"),
    )
    return result.model_dump()


if __name__ == "__main__":
    _pdf_worker()
