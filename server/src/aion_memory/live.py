"""Short-lived, user-started loopback receiver. No discovery of apps or chat files."""

from __future__ import annotations

import json
import re
import secrets
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, ValidationError

from .notes import MemoryFormatError
from .store import Vault

MAX_BYTES = 4 * 1024 * 1024
DURATION = 4 * 60 * 60


class Turn(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    role: Literal["user", "assistant"]
    text: str = Field(min_length=1, max_length=256_000)


class Snapshot(BaseModel):
    model_config = ConfigDict(extra="forbid")
    thread: str = Field(pattern=r"^[a-zA-Z0-9_.-]{1,120}$")
    provider: Literal[
        "ChatGPT",
        "Claude",
        "Gemini",
        "Grok",
        "Codex",
        "Antigravity",
        "LM Studio",
        "Claude Code",
        "CLI",
    ]
    messages: list[Turn] = Field(min_length=1, max_length=4000)


class Receiver:
    """One app session, bound to one vault object until stopped, switched or expired."""

    def __init__(self) -> None:
        self.lock = threading.RLock()
        self.listener: ThreadingHTTPServer | None = None
        self.vault: Vault | None = None
        self.key = ""
        self.until = 0.0
        self.saved = 0
        self.timer: threading.Timer | None = None

    def stop(self) -> None:
        with self.lock:
            if self.timer:
                self.timer.cancel()
            self.vault = None
            self.key = ""
            self.saved = 0
            if self.listener:
                self.listener.shutdown()
                self.listener.server_close()
                self.listener = None

    def _expire(self, key: str) -> None:
        with self.lock:
            if key == self.key:
                self.stop()

    def control(self, vault: Vault, action: str) -> dict[str, Any]:
        with self.lock:
            if self.vault is not None and self.vault is not vault:
                raise MemoryFormatError("Vault changed. Reopen Sources.")
            if action == "stop":
                self.stop()
            elif action == "start" and self.listener is None:
                listener = ThreadingHTTPServer(("127.0.0.1", 0), self._handler())
                self.key = secrets.token_urlsafe(32)
                self.vault = vault
                self.until = time.monotonic() + DURATION
                self.listener = listener
                self.timer = threading.Timer(DURATION, self._expire, (self.key,))
                self.timer.daemon = True
                self.timer.start()
                threading.Thread(target=listener.serve_forever, args=(0.1,), daemon=True).start()
            if not self.listener:
                return {"active": False}
            return {
                "active": True,
                "saved": self.saved,
                "remaining": max(0, int(self.until - time.monotonic())),
                "pairing": f"{self.listener.server_port}.{self.key}",
            }

    def _handler(self) -> type[BaseHTTPRequestHandler]:
        owner = self

        class Handler(BaseHTTPRequestHandler):
            timeout = 5.0

            def log_message(self, format: str, *args: Any) -> None:
                pass

            def reply(self, status: int) -> None:
                self.send_response(status)
                self.send_header("Cache-Control", "no-store")
                self.send_header("Content-Length", "0")
                self.end_headers()

            def authorized(self) -> bool:
                auth = self.headers.get("Authorization", "")
                origin = self.headers.get("Origin")
                return bool(
                    owner.listener is self.server
                    and owner.key
                    and self.path == "/turns"
                    and self.headers.get("Host") == f"127.0.0.1:{self.server.server_port}"
                    and (origin is None or re.fullmatch(r"chrome-extension://[a-p]{32}", origin))
                    and time.monotonic() < owner.until
                    and auth.isascii()
                    and secrets.compare_digest(auth, "Bearer " + owner.key)
                )

            def do_POST(self) -> None:
                from . import sources

                with owner.lock:
                    if not self.authorized():
                        return self.reply(403)
                try:
                    size = int(self.headers.get("Content-Length", "0"))
                    if (
                        not 0 < size <= MAX_BYTES
                        or self.headers.get_content_type() != "application/json"
                    ):
                        return self.reply(413)
                    snap = Snapshot.model_validate(json.loads(self.rfile.read(size)))
                    with owner.lock:
                        if not self.authorized() or owner.vault is None:
                            return self.reply(403)
                        result = sources.insert_live(
                            owner.vault,
                            snap.thread,
                            snap.provider,
                            [turn.model_dump() for turn in snap.messages],
                        )
                        if isinstance(result, dict) and result.get("excluded"):
                            return self.reply(409)
                        if isinstance(result, dict) and result.get("changed"):
                            owner.saved += 1
                except (ValueError, ValidationError, MemoryFormatError, RecursionError):
                    self.reply(400)
                except Exception:
                    self.reply(500)
                else:
                    self.reply(204)

        return Handler
