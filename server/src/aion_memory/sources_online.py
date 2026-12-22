"""Read-only imports from fixed provider hosts. Credentials have request lifetime."""

from __future__ import annotations

import http.client
import json
import re
import time
from collections.abc import Iterator
from typing import Any
from urllib.parse import urlencode
from uuid import UUID

from .notes import MemoryFormatError
from .sources_parse import Thread, Turn, stamp

HOSTS = {
    "Google Docs": "docs.googleapis.com",
    "Readwise": "readwise.io",
    "Notion": "api.notion.com",
}


class _Reader:
    def __init__(self, source: str, token: str):
        self.host = HOSTS[source]
        self.headers = {"Authorization": ("Token " if source == "Readwise" else "Bearer ") + token}
        if source == "Notion":
            self.headers["Notion-Version"] = "2025-09-03"
        self.remaining = 32 * 1024 * 1024
        self.deadline = time.monotonic() + 90
        self.calls = 0

    def get(self, path: str) -> dict[str, Any]:
        if self.calls >= 100 or time.monotonic() >= self.deadline:
            raise MemoryFormatError("Import too large. Choose a smaller selection.")
        if self.calls:
            time.sleep(0.35)
        self.calls += 1
        connection = http.client.HTTPSConnection(self.host, timeout=15)
        try:
            connection.request("GET", path, headers=self.headers)
            response = connection.getresponse()
            if response.status == 429:
                raise MemoryFormatError("The provider's rate limit was reached. Try again later.")
            if response.status != 200:
                raise MemoryFormatError("Import denied. Check the document ID, access and token.")
            data = response.read(self.remaining + 1)
            self.remaining -= len(data)
            if self.remaining < 0:
                raise MemoryFormatError("Import exceeds 32 MiB. Choose a smaller selection.")
            result: dict[str, Any] = json.loads(data)
            return result
        finally:
            connection.close()


def _google(data: Any) -> Iterator[str]:
    if isinstance(data, list):
        for item in data:
            yield from _google(item)
    elif isinstance(data, dict):
        if "textRun" in data:
            yield data["textRun"]["content"]
        else:
            for field in (
                "tabs",
                "documentTab",
                "body",
                "content",
                "paragraph",
                "elements",
                "table",
                "tableRows",
                "tableCells",
                "tableOfContents",
                "childTabs",
            ):
                if field in data:
                    yield from _google(data[field])


def _notion(api: _Reader, page: str) -> Iterator[str]:
    path = f"/v1/blocks/{page}/children"
    cursor = ""
    while True:
        result = api.get(path + ("?" + urlencode({"start_cursor": cursor}) if cursor else ""))
        for block in result["results"]:
            kind = block["type"]
            if kind in {"child_page", "child_database", "link_to_page", "synced_block"}:
                continue
            value = block.get(kind) or {}
            for parts in [value.get("rich_text", []), *value.get("cells", [])]:
                text = "".join(part["plain_text"] for part in parts)
                if text.strip():
                    yield text
            if block.get("has_children"):
                yield from _notion(api, str(UUID(block["id"])))
        if not result["has_more"]:
            return
        cursor = result["next_cursor"]


def _readwise(api: _Reader, target: str) -> Iterator[Thread]:
    params = {"ids": target} if target else {}
    while True:
        result = api.get("/api/v2/export/" + ("?" + urlencode(params) if params else ""))
        for book in result["results"]:
            turns = []
            for item in book["highlights"]:
                if item.get("is_deleted") or not item.get("text"):
                    continue
                sent = stamp(item.get("highlighted_at") or item.get("created_at"))
                ref = str(item["id"])
                turns.append(Turn(item["text"], "document", book.get("author") or "", sent, ref))
                if item.get("note"):
                    turns.append(Turn(item["note"], "user", "", sent, ref + "-note", ref))
            if turns and not book.get("is_deleted"):
                yield Thread(book["title"], "Readwise", turns, str(book["user_book_id"]))
        if not result.get("nextPageCursor"):
            return
        params["pageCursor"] = result["nextPageCursor"]


def fetch(source: str, token: str, target: str) -> list[Thread]:
    if source not in HOSTS or not re.fullmatch(r"[!-~]{1,8192}", token):
        raise MemoryFormatError("Choose a provider and enter its access token.")
    try:
        api = _Reader(source, token)
        if source == "Google Docs":
            if not re.fullmatch(r"[a-zA-Z0-9_-]{1,256}", target):
                raise MemoryFormatError("Enter the document ID from the Google Docs URL.")
            doc = api.get(f"/v1/documents/{target}?includeTabsContent=true")
            threads = [Thread(doc["title"], source, [Turn("".join(_google(doc)))], target)]
        elif source == "Notion":
            page = str(UUID(target))
            info = api.get("/v1/pages/" + page)
            title = "".join(
                part["plain_text"]
                for prop in info["properties"].values()
                for part in prop.get("title", [])
            )
            threads = [
                Thread(
                    title or "Notion page",
                    source,
                    [Turn("\n".join(_notion(api, page)))],
                    page,
                    stamp(info.get("created_time")),
                )
            ]
        else:
            if target and not re.fullmatch(r"[0-9]+(,[0-9]+)*", target):
                raise MemoryFormatError("Enter comma-separated numeric book IDs or leave blank.")
            threads = list(_readwise(api, target))
        if not any(t.text.strip() for thread in threads for t in thread.turns):
            raise MemoryFormatError("The provider returned no readable text.")
        return threads
    except MemoryFormatError:
        raise
    except Exception:
        raise MemoryFormatError(
            "Unable to read this selection. Check the ID and connection."
        ) from None
