"""Decode selected files into dated threads. Text is never interpreted as markup."""

from __future__ import annotations

import csv
import hashlib
import json
import re
from collections.abc import Iterator
from dataclasses import dataclass
from datetime import UTC, datetime
from io import StringIO
from pathlib import Path
from typing import Any

from . import imports
from .notes import MemoryFormatError
from .sources_local import ocr

MAX_BYTES = 23 * 1024 * 1024
FORMATS = {*imports.DOCUMENTS, "json", "csv", "png", "jpg", "jpeg"}


def key(*parts: str) -> str:
    return hashlib.sha256(json.dumps(parts, ensure_ascii=False).encode()).hexdigest()[:32]


@dataclass
class Turn:
    text: str
    role: str = "document"
    author: str = ""
    sent: str = ""
    ref: str = ""
    parent: str = ""


@dataclass
class Thread:
    title: str
    source: str
    turns: list[Turn]
    ref: str = ""
    created: str = ""


def stamp(value: Any) -> str:
    if value is None:
        return ""
    try:
        if isinstance(value, int | float) or str(value).isdigit():
            seconds = float(value)
            if seconds > 100000000000:
                seconds /= 1000
            return datetime.fromtimestamp(seconds, UTC).isoformat()
        return datetime.fromisoformat(str(value)).isoformat()
    except (ValueError, OSError, OverflowError):
        return ""


def _visible(message: dict[str, Any], telegram: bool) -> str:
    meta = message.get("metadata") or {}
    if (
        message.get("channel") == "analysis"
        or message.get("thought")
        or meta.get("is_visually_hidden_from_conversation")
        or message.get("type") == "service"
    ):
        return ""
    data = (
        message.get("text")
        or message.get("content")
        or message.get("parts")
        or message.get("value")
        or message.get("Contents")
    )
    if isinstance(data, dict):
        if data.get("content_type") not in (None, "text", "multimodal_text"):
            return ""
        data = data.get("parts", data.get("text"))
    if isinstance(data, list):
        parts = []
        for part in data:
            if isinstance(part, dict) and not part.get("thought"):
                if telegram or part.get("type", "text") == "text":
                    part = part.get("text")
            if isinstance(part, str):
                parts.append(part)
        return ("" if telegram else "\n").join(parts)
    return data if isinstance(data, str) else ""


def _turn(message: dict[str, Any], source: str, ref: str, parent: str) -> Turn | None:
    text = _visible(message, source == "Telegram")
    if not text.strip():
        return None
    author = message.get("author") or {}
    if not isinstance(author, dict):
        author = {"name": author}
    name = author.get("name") or author.get("username") or ""
    role = str(
        author.get("role")
        or message.get("role")
        or message.get("sender")
        or message.get("from")
        or ""
    ).casefold()
    if source == "Telegram":
        name, role = message.get("from") or "", "user"
    elif source == "Discord":
        role = "assistant" if author.get("isBot") or author.get("bot") else "user"
    elif role in {"assistant", "gpt", "model", "bot", "ai"}:
        role = "assistant"
    elif role in {"user", "human"}:
        role = "user"
    elif not role or role in {"system", "tool", "developer", "function"}:
        return None
    else:
        name, role = name or role, "other"
    date = next(
        (
            message.get(field)
            for field in (
                "create_time",
                "created_at",
                "timestamp",
                "date_unixtime",
                "date",
                "Timestamp",
                "time",
            )
            if message.get(field) is not None
        ),
        None,
    )
    reference = message.get("reference") or message.get("message_reference") or {}
    parent = str(
        parent
        or message.get("reply_to_message_id")
        or reference.get("messageId")
        or reference.get("message_id")
        or message.get("parent_message_uuid")
        or ""
    )
    return Turn(text, role, str(name), stamp(date), ref, parent)


def _json(data: Any, filename: str) -> Iterator[Thread]:
    if isinstance(data, dict):
        if isinstance(data.get("chats"), dict):
            data = data["chats"]["list"]
        elif isinstance(data.get("conversations"), list):
            data = data["conversations"]
    if not isinstance(data, list):
        data = [data]
    if not data:
        return
    if not any(field in data[0] for field in ("messages", "contents", "chat_messages", "mapping")):
        data = [{"messages": data}]
    for index, chat in enumerate(data):
        turns: list[Turn] = []
        channel = chat.get("channel") or {}
        title = str(chat.get("title") or chat.get("name") or channel.get("name") or filename)
        chat_id = str(
            chat.get("id")
            or chat.get("uuid")
            or chat.get("conversation_id")
            or channel.get("id")
            or index
        )
        if "mapping" in chat:
            source = "ChatGPT"
            # All visible branches, even when current_node points at a later edit.
            for node_id, node in chat["mapping"].items():
                item = _turn(node.get("message") or {}, source, node_id, node.get("parent") or "")
                if item:
                    turns.append(item)
            turns.sort(key=lambda item: item.sent)
        else:
            records = chat.get("messages") or chat.get("contents") or chat.get("chat_messages")
            if not records:
                continue
            sample = records[0]
            source = "JSON"
            if "chat_messages" in chat:
                source = "Claude"
            elif channel or "Contents" in sample or ("author" in sample and "timestamp" in sample):
                source = "Discord"
            elif "contents" in chat or "parts" in sample or "titleUrl" in sample:
                source = "Gemini"
            elif (
                "from_id" in sample
                or "date_unixtime" in sample
                or chat.get("type")
                in (
                    "personal_chat",
                    "private_group",
                    "public_group",
                    "private_supergroup",
                    "bot_chat",
                )
            ):
                source = "Telegram"
            for pos, message in enumerate(records):
                ref = str(message.get("id") or message.get("uuid") or message.get("ID") or pos)
                if source == "Gemini" and message.get("title") and "time" in message:
                    # Google Takeout My Activity includes prompts only in some exports.
                    message = {**message, "role": "user", "text": message["title"]}
                item = _turn(message, source, ref, "")
                if item:
                    turns.append(item)
        if turns:
            created = stamp(chat.get("create_time") or chat.get("created_at"))
            yield Thread(title, source, turns, chat_id, created)


_WHATSAPP = re.compile(
    r"^\[?(\d{1,4}[./-]\d{1,2}[./-]\d{2,4}),?\s+"
    r"(\d{1,2}:\d\d(?::\d\d)?(?:\s*[AP]\.?M\.?)?)\]?\s+(?:-\s+)?(.*)$",
    re.I,
)


def _whatsapp(text: str) -> list[Turn]:
    turns: list[Turn] = []
    active = False
    for line in text.replace("\u200e", "").replace("\u200f", "").splitlines():
        match = _WHATSAPP.match(line)
        if not match:
            if active:
                turns[-1].text += "\n" + line
            continue
        date, clock, message = match.groups()
        author, sep, body = message.partition(": ")
        active = bool(sep)
        if active:
            # Preserve ambiguous numeric dates in their original locale.
            turns.append(Turn(body, "user", author, date + " " + clock))
    return turns


def parse(name: str, raw: bytes) -> list[Thread]:
    fmt = Path(name).suffix.lower().lstrip(".")
    if not raw or len(raw) > MAX_BYTES or fmt not in FORMATS:
        raise MemoryFormatError("Choose a supported, nonempty file up to 23 MiB.")
    try:
        if fmt == "json":
            threads = list(_json(json.loads(raw.decode("utf-8-sig")), name))
        elif fmt == "csv":
            rows = csv.DictReader(StringIO(raw.decode("utf-8-sig")))
            if not {"ID", "Timestamp", "Contents"} <= set(rows.fieldnames or []):
                raise MemoryFormatError("Choose a Discord messages CSV export.")
            threads = list(_json(list(rows), name))
        elif fmt in {"jpg", "jpeg", "png"}:
            threads = [Thread(name, "Image OCR", [Turn(ocr(raw))])]
        else:
            if fmt in {"pdf", "docx"}:
                if len(raw) > imports.MAX_BYTES:
                    raise MemoryFormatError("Choose a PDF or DOCX up to 4 MiB.")
                text = imports._pdf(raw) if fmt == "pdf" else "\n".join(imports._docx(raw))
            else:
                text = raw.decode("utf-8-sig")
            messages = _whatsapp(text) if fmt == "txt" else []
            threads = [
                Thread(
                    name,
                    "WhatsApp" if messages else imports.DOCUMENTS[fmt],
                    messages or [Turn(text)],
                )
            ]
        if not threads or not any(turn.text.strip() for t in threads for turn in t.turns):
            raise MemoryFormatError("No supported messages or readable text found.")
        return threads
    except MemoryFormatError:
        raise
    except Exception:
        raise MemoryFormatError(
            "Could not decode the file. Check its format and encoding."
        ) from None
