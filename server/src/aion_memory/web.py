"""Local HTTP API and SPA host for Aion Memory."""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import threading
from datetime import datetime
from pathlib import Path
from typing import Any, Literal
from uuid import uuid4

import uvicorn
from filelock import FileLock, Timeout
from pydantic import BaseModel, ConfigDict, Field, ValidationError
from starlette.applications import Starlette
from starlette.concurrency import run_in_threadpool
from starlette.middleware import Middleware
from starlette.middleware.cors import CORSMiddleware
from starlette.requests import Request
from starlette.responses import FileResponse, JSONResponse, Response
from starlette.routing import Mount, Route
from starlette.staticfiles import StaticFiles

from . import automatic, history, knowledge, live, project_files, team_store
from .graph import memory_nodes
from .notes import HEADER, Importance, Kind, MemoryFormatError, Note, tag_name
from .shared import ASSISTANTS, OVERVIEWS, WRITERS, SharedVault, _split, note_details
from .store import Vault, _validate_entry

Mode = Literal["shared", "standalone"]

REPO_ROOT = Path(__file__).resolve().parents[3]
DEFAULT_STANDALONE = REPO_ROOT / "vault"
DEFAULT_PLUGIN_DATA = DEFAULT_STANDALONE / ".obsidian" / "plugins" / "aion-shared" / "data.json"
DEFAULT_ARTWORK = DEFAULT_STANDALONE / "00_System" / "Aion cortex.png"
DEFAULT_DIST_DIR = REPO_ROOT / "web" / "dist"

STATUS_OVERVIEW_ORDER = (
    "Memory Index.md",
    "About Me.md",
    "Projects.md",
    "Rules & Instructions.md",
    "Decisions & Lessons.md",
    "Mistakes & Corrections.md",
    "Session History.md",
)
LIST_OVERVIEW_ORDER = (
    "About Me.md",
    "Rules & Instructions.md",
    "Projects.md",
    "Decisions & Lessons.md",
    "Mistakes & Corrections.md",
    "Session History.md",
    "Memory Index.md",
)
ALLOWED_ORIGINS = [
    "http://127.0.0.1:5173",
    "http://localhost:5173",
    "http://127.0.0.1:8787",
    "http://localhost:8787",
]


class SwitchVaultRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")
    mode: Mode


class EnabledRequest(BaseModel):
    model_config = ConfigDict(extra="forbid", strict=True)
    enabled: bool


class DesktopFact(automatic.Candidate):
    """One marked fact deliberately handed to the local app, with no edit authority."""

    aion: Literal["Gemini", "ChatGPT"]


class SaveMemoryRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")
    title: str
    content: str
    type: Kind
    importance: Importance = "medium"
    tags: list[str] = Field(default_factory=list)
    links: list[str] = Field(default_factory=list)
    project: str | None = None
    assistant: str | None = "Antigravity"


class OverviewUpdateRequest(BaseModel):
    model_config = ConfigDict(extra="forbid")
    content: str


def _is_shared_dir(path: Path) -> bool:
    try:
        _validate_entry(path, directory=True)
        _validate_entry(path / "Memory Index.md")
        _validate_entry(path / "Memories", directory=True)
        _validate_entry(path / "Sessions", directory=True)
    except (OSError, MemoryFormatError):
        return False
    return True


def _is_standalone_dir(path: Path) -> bool:
    try:
        _validate_entry(path, directory=True)
    except (OSError, MemoryFormatError):
        return False
    return True


def _detect_shared_from_plugin(plugin_data_path: Path) -> Path | None:
    if not plugin_data_path.is_file():
        return None
    try:
        payload = json.loads(plugin_data_path.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        return None
    folder = payload.get("folder") if isinstance(payload, dict) else None
    if not isinstance(folder, str) or not folder.strip():
        return None
    candidate = Path(folder).expanduser()
    if not _is_shared_dir(candidate):
        return None
    return candidate.resolve()


class VaultState:
    """Thread-safe active vault selector supporting shared and standalone modes."""

    def __init__(
        self,
        *,
        shared_path: Path | None,
        standalone_path: Path | None,
        mode: Mode,
    ) -> None:
        self._lock = threading.RLock()
        self.shared_path = shared_path
        self.standalone_path = standalone_path
        self.mode: Mode = mode
        self.vault: Vault = self._open(mode)

    @classmethod
    def auto_detect(
        cls,
        *,
        vault_path: Path | None = None,
        shared_path: Path | None = None,
        standalone_path: Path | None = None,
        plugin_data_path: Path = DEFAULT_PLUGIN_DATA,
    ) -> VaultState:
        if shared_path is not None or standalone_path is not None:
            resolved_shared = shared_path.expanduser().resolve() if shared_path else None
            resolved_standalone = (
                standalone_path.expanduser().resolve() if standalone_path else None
            )
            if vault_path is not None:
                target = vault_path.expanduser().resolve(strict=True)
                mode: Mode = "shared" if (target / "Memory Index.md").is_file() else "standalone"
                if mode == "shared":
                    resolved_shared = target
                else:
                    resolved_standalone = target
            elif resolved_shared is not None and _is_shared_dir(resolved_shared):
                mode = "shared"
            elif resolved_standalone is not None:
                mode = "standalone"
            else:
                raise ValueError("No valid vault directory configured.")
            return cls(
                shared_path=resolved_shared if resolved_shared and _is_shared_dir(resolved_shared) else None,
                standalone_path=resolved_standalone
                if resolved_standalone and _is_standalone_dir(resolved_standalone)
                else None,
                mode=mode,
            )

        env_vault = os.environ.get("OBSIDIAN_VAULT_PATH", "").strip()
        override = vault_path if vault_path is not None else (Path(env_vault) if env_vault else None)
        detected_shared = _detect_shared_from_plugin(plugin_data_path)
        detected_standalone = (
            DEFAULT_STANDALONE.resolve() if _is_standalone_dir(DEFAULT_STANDALONE) else None
        )

        if override is not None:
            resolved = override.expanduser().resolve(strict=True)
            if (resolved / "Memory Index.md").is_file():
                return cls(
                    shared_path=resolved,
                    standalone_path=detected_standalone,
                    mode="shared",
                )
            return cls(
                shared_path=detected_shared,
                standalone_path=resolved,
                mode="standalone",
            )

        if detected_shared is not None:
            return cls(
                shared_path=detected_shared,
                standalone_path=detected_standalone,
                mode="shared",
            )
        if detected_standalone is not None:
            return cls(
                shared_path=None,
                standalone_path=detected_standalone,
                mode="standalone",
            )
        raise ValueError("No Obsidian vault or shared AI Memory directory found.")

    def _open(self, mode: Mode) -> Vault:
        if mode == "shared":
            if self.shared_path is None:
                raise ValueError("Shared vault mode is not available.")
            return SharedVault(self.shared_path, "Antigravity")
        if self.standalone_path is None:
            raise ValueError("Standalone vault mode is not available.")
        return Vault(self.standalone_path)

    def available_modes(self) -> list[Mode]:
        modes: list[Mode] = []
        if self.shared_path is not None and _is_shared_dir(self.shared_path):
            modes.append("shared")
        if self.standalone_path is not None and _is_standalone_dir(self.standalone_path):
            modes.append("standalone")
        return modes

    def switch(self, mode: Mode) -> tuple[Mode, Vault]:
        with self._lock:
            if mode not in self.available_modes():
                raise MemoryFormatError(f"Vault mode '{mode}' is not available.")
            self.vault = self._open(mode)
            self.mode = mode
            return self.mode, self.vault

    def current(self) -> tuple[Mode, Vault]:
        with self._lock:
            return self.mode, self.vault


def _format_mtime(mtime_ns: int) -> str:
    return datetime.fromtimestamp(mtime_ns / 1_000_000_000).isoformat(timespec="seconds")


def _snippet(content: str) -> str:
    line = " ".join(content.split())
    if not line:
        return ""
    return line[:210].strip() + ("…" if len(line) > 210 else "")


def _existing_overviews(vault: Vault, order: tuple[str, ...]) -> list[str]:
    if not isinstance(vault, SharedVault):
        return []
    found: list[str] = []
    for name in order:
        target = vault.root / name
        try:
            _validate_entry(target)
            found.append(name)
        except (OSError, MemoryFormatError):
            continue
    return found


def _note_payload(note: Note, mode: Mode, vault: Vault) -> dict[str, Any]:
    display_title, assistant, updated_by, project = note_details(note, mode)
    return {
        "path": note.path,
        "title": note.title,
        "display_title": display_title,
        "metadata": note.metadata.model_dump(mode="json"),
        "content": note.content,
        "markdown": note.markdown,
        "is_overview": isinstance(vault, SharedVault) and note.path in OVERVIEWS,
        "assistant": assistant,
        "updated_by": updated_by,
        "project": project,
    }


def _status_payload(state: VaultState, *, desktop: bool = False) -> dict[str, Any]:
    mode, vault = state.current()
    total = core = entity = episodic = high_priority = active_projects = 0
    has_imports = False
    for note, _ in vault._scan():
        total += 1
        has_imports |= "reviewed-import" in note.metadata.tags
        if note.metadata.type == "core":
            core += 1
            if note.metadata.importance == "high":
                high_priority += 1
        elif note.metadata.type == "entity":
            entity += 1
            if "active" in note.metadata.tags and "project" in note.metadata.tags:
                active_projects += 1
        elif note.metadata.type == "episodic":
            episodic += 1
    return {
        "mode": mode,
        "vault_path": str(vault.root),
        "available_modes": state.available_modes(),
        "auto_memory": isinstance(vault, SharedVault) and automatic.enabled(vault),
        "desktop": desktop,
        **({"history_enabled": history.enabled(vault)} if desktop else {}),
        "desktop_capture": desktop and isinstance(vault, SharedVault),
        "assistants": list(WRITERS if has_imports else ASSISTANTS),
        "counts": {
            "total": total,
            "core": core,
            "entity": entity,
            "episodic": episodic,
            "high_priority": high_priority,
            "active_projects": active_projects,
        },
        "overviews": _existing_overviews(vault, STATUS_OVERVIEW_ORDER),
    }


def _error_response(exc: Exception) -> JSONResponse:
    if isinstance(exc, ValidationError):
        issue = exc.errors(include_input=False)[0]
        loc = ".".join(str(part) for part in issue["loc"])
        msg = f"Invalid request field {loc}: {issue['msg']}" if loc else issue["msg"]
        return JSONResponse({"detail": msg}, status_code=400)
    if isinstance(exc, json.JSONDecodeError):
        return JSONResponse({"detail": "Invalid JSON request body."}, status_code=400)
    if isinstance(exc, FileNotFoundError):
        return JSONResponse({"detail": "Requested resource not found."}, status_code=404)
    if isinstance(exc, MemoryFormatError):
        msg = str(exc)
        if msg.startswith("Memory not found:") or msg == "The shared note does not exist.":
            return JSONResponse({"detail": msg}, status_code=404)
        return JSONResponse({"detail": msg}, status_code=400)
    if isinstance(exc, Timeout):
        return JSONResponse({"detail": "Another writer is busy. Retry the save."}, status_code=409)
    if isinstance(exc, OSError):
        return JSONResponse({"detail": "Could not access the vault."}, status_code=500)
    return JSONResponse({"detail": "Internal server error."}, status_code=500)


async def _parse_json(request: Request, maximum: int | None = None) -> dict[str, Any]:
    raw = bytearray()
    async for chunk in request.stream():
        if maximum is not None and len(raw) + len(chunk) > maximum:
            raise MemoryFormatError("Request is too large.")
        raw.extend(chunk)
    if not raw.strip():
        raise MemoryFormatError("Request body must be a JSON object.")
    try:
        data = json.loads(raw)
    except (ValueError, UnicodeError, RecursionError) as exc:
        raise MemoryFormatError("Invalid JSON request body.") from exc
    if not isinstance(data, dict):
        raise MemoryFormatError("Request body must be a JSON object.")
    return data


def _read_overview_record(vault: SharedVault, name: str) -> dict[str, str]:
    target = vault.root / name
    _validate_entry(target)
    try:
        raw = target.read_text(encoding="utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")
    except UnicodeDecodeError as exc:
        raise MemoryFormatError(f"Overview must be UTF-8: {name}") from exc
    _, body = _split(raw)
    updated = datetime.fromtimestamp(target.stat().st_mtime).isoformat(timespec="seconds")
    return {
        "name": name,
        "title": name[:-3],
        "content": body,
        "updated": updated,
    }


def _write_overview_record(vault: SharedVault, name: str, content: str) -> dict[str, str]:
    if "\x00" in content or not content.strip():
        raise MemoryFormatError("Supply non-empty Markdown content without null bytes.")
    normalized = content.replace("\r\n", "\n").replace("\r", "\n").strip()
    lock = vault.root / ".aion.lock"
    try:
        _validate_entry(lock)
    except FileNotFoundError:
        pass
    with FileLock(str(lock), timeout=10):
        target = vault.root / name
        _validate_entry(target)
        try:
            existing_raw = (
                target.read_text(encoding="utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")
            )
        except UnicodeDecodeError as exc:
            raise MemoryFormatError(f"Overview must be UTF-8: {name}") from exc

        if normalized.startswith("---\n") or normalized == "---":
            _, body = _split(normalized)
            if not body:
                raise MemoryFormatError("Supply non-empty Markdown content.")
            final_text = f"{normalized}\n"
            returned_body = body
        else:
            existing_match = HEADER.match(existing_raw)
            if existing_match:
                _split(existing_raw)
                final_text = f"---\n{existing_match[1]}---\n\n{normalized}\n"
            else:
                final_text = f"{normalized}\n"
            returned_body = normalized

        fd, tmp_name = tempfile.mkstemp(dir=target.parent, prefix=".aion-", suffix=".tmp")
        temp = Path(tmp_name)
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as output:
                output.write(final_text)
                output.flush()
                os.fsync(output.fileno())
            _validate_entry(target)
            os.replace(temp, target)
        finally:
            temp.unlink(missing_ok=True)

        updated = datetime.fromtimestamp(target.stat().st_mtime).isoformat(timespec="seconds")
        return {
            "name": name,
            "title": name[:-3],
            "content": returned_body,
            "updated": updated,
        }


def _compile_context_pack(state: VaultState) -> dict[str, Any]:
    mode, vault = state.current()
    updated_at = datetime.now().astimezone().isoformat(timespec="seconds")
    notes_with_mtime = list(vault._scan())

    sections: list[dict[str, Any]] = []
    blocks: list[str] = [
        "# Aion Memory Context Pack",
        f"_Mode: {mode} · Vault: {vault.root.name} · Generated: {updated_at}_",
    ]

    if isinstance(vault, SharedVault):
        for key, filename in (("about_me", "About Me.md"), ("rules", "Rules & Instructions.md")):
            if filename in _existing_overviews(vault, (filename,)):
                rec = _read_overview_record(vault, filename)
                if rec["content"].strip():
                    section_text = f"## {rec['title']}\n\n{rec['content'].strip()}"
                    blocks.append(section_text)
                    sections.append(
                        {
                            "id": key,
                            "title": rec["title"],
                            "count": 1,
                            "char_count": len(section_text),
                        }
                    )

    def _format_notes(notes: list[tuple[Note, int]]) -> str:
        rendered: list[str] = []
        for note, _ in notes:
            display_title, assistant, _, project = note_details(note, mode)
            meta_parts = [f"path: `{note.path}`", f"importance: {note.metadata.importance}"]
            if note.metadata.tags:
                meta_parts.append("tags: " + ", ".join(f"#{t}" for t in note.metadata.tags))
            if assistant:
                meta_parts.append(f"assistant: {assistant}")
            if project:
                meta_parts.append(f"project: {project}")
            rendered.append(
                f"### {display_title}\n_{' · '.join(meta_parts)}_\n\n{note.content.strip()}"
            )
        return "\n\n".join(rendered)

    high_core = sorted(
        (
            (n, mt)
            for n, mt in notes_with_mtime
            if n.metadata.type == "core" and n.metadata.importance == "high"
        ),
        key=lambda item: (-item[1], item[0].path),
    )
    if high_core:
        section_text = "## High-Priority Core Memories\n\n" + _format_notes(high_core)
        blocks.append(section_text)
        sections.append(
            {
                "id": "high_priority_core",
                "title": "High-Priority Core Memories",
                "count": len(high_core),
                "char_count": len(section_text),
            }
        )

    active_entities = sorted(
        (
            (n, mt)
            for n, mt in notes_with_mtime
            if n.metadata.type == "entity" and "active" in n.metadata.tags
        ),
        key=lambda item: (0 if "project" in item[0].metadata.tags else 1, -item[1], item[0].path),
    )
    if active_entities:
        section_text = "## Active Projects & Entities\n\n" + _format_notes(active_entities)
        blocks.append(section_text)
        sections.append(
            {
                "id": "active_entities",
                "title": "Active Projects & Entities",
                "count": len(active_entities),
                "char_count": len(section_text),
            }
        )

    recent_sessions = sorted(
        ((n, mt) for n, mt in notes_with_mtime if n.metadata.type == "episodic"),
        key=lambda item: (-item[1], item[0].path),
    )[:5]
    if recent_sessions:
        section_text = "## Recent Sessions\n\n" + _format_notes(recent_sessions)
        blocks.append(section_text)
        sections.append(
            {
                "id": "recent_sessions",
                "title": "Recent Sessions",
                "count": len(recent_sessions),
                "char_count": len(section_text),
            }
        )

    markdown = "\n\n".join(blocks).strip() + "\n"
    char_count = len(markdown)
    token_estimate = (char_count + 3) // 4 if char_count else 0
    return {
        "markdown": markdown,
        "char_count": char_count,
        "token_estimate": token_estimate,
        "sections": sections,
        "updated_at": updated_at,
    }


def create_app(
    *,
    vault_path: Path | None = None,
    shared_path: Path | None = None,
    standalone_path: Path | None = None,
    plugin_data_path: Path = DEFAULT_PLUGIN_DATA,
    artwork_path: Path = DEFAULT_ARTWORK,
    dist_dir: Path = DEFAULT_DIST_DIR,
    desktop: bool = False,
) -> Starlette:
    """Create the configured Starlette ASGI application."""
    state = VaultState.auto_detect(
        vault_path=vault_path,
        shared_path=shared_path,
        standalone_path=standalone_path,
        plugin_data_path=plugin_data_path,
    )
    # A previous confirmation must not survive switching away and back.
    history_session = uuid4().hex
    receiver = live.Receiver()

    async def get_status(request: Request) -> Response:
        try:
            return JSONResponse(_status_payload(state, desktop=desktop))
        except Exception as exc:
            return _error_response(exc)

    async def switch_vault(request: Request) -> Response:
        nonlocal history_session
        try:
            body = SwitchVaultRequest.model_validate(await _parse_json(request))
            with receiver.lock:
                state.switch(body.mode)
                receiver.stop()
                history_session = uuid4().hex
            return JSONResponse(_status_payload(state, desktop=desktop))
        except Exception as exc:
            return _error_response(exc)

    async def set_auto_memory(request: Request) -> Response:
        try:
            body = EnabledRequest.model_validate(await _parse_json(request))
            _, vault = state.current()
            if not isinstance(vault, SharedVault):
                raise MemoryFormatError("Smart Auto-Memory requires a shared vault.")
            automatic.set_enabled(vault, body.enabled)
            return JSONResponse(_status_payload(state, desktop=desktop))
        except Exception as exc:
            return _error_response(exc)

    async def capture_desktop_fact(request: Request) -> Response:
        try:
            _, vault = state.current()
            if not isinstance(vault, SharedVault):
                raise MemoryFormatError("Select the shared vault for desktop captures.")
            raw = await request.body()
            if len(raw) > 8192:
                raise MemoryFormatError("Copy just the single Aion fact.")
            item = DesktopFact.model_validate_json(raw)
            if item.previous_fact is not None or item.links:
                raise MemoryFormatError("Desktop facts cannot edit notes or supply links.")
            writer = SharedVault(vault.root, item.aion)
            return JSONResponse(automatic.capture(writer, item).model_dump())
        except Exception as exc:
            return _error_response(exc)

    async def discover(request: Request) -> Response:
        local = str(request.base_url).rstrip("/")
        if not desktop and (
            request.url.hostname not in ("127.0.0.1", "localhost", "::1")
            or not request.client or request.client.host not in ("127.0.0.1", "::1")
            or request.headers.get("origin", local) not in {*ALLOWED_ORIGINS, local}
        ):
            return JSONResponse({"detail": "Local Aion access required."}, status_code=403)
        try:
            _, vault = state.current()
            body = await _parse_json(request, 8192)
            action = request.path_params["action"]
            if action == "ask":
                result = await run_in_threadpool(
                    knowledge.ask, vault, knowledge.Question.model_validate(body)
                )
            elif action == "related":
                result = await run_in_threadpool(
                    knowledge.related, vault, knowledge.Related.model_validate(body)
                )
            elif action == "insights":
                result = await run_in_threadpool(
                    knowledge.insights, vault, knowledge.Scope.model_validate(body)
                )
            else:
                return JSONResponse({"detail": "Not found."}, status_code=404)
            if state.current()[1] is not vault:
                return JSONResponse({"detail": "Vault changed. Retry."}, status_code=409)
            return JSONResponse(result, headers={"Cache-Control": "no-store"})
        except Exception as exc:
            return _error_response(exc)

    async def workspace(request: Request) -> Response:
        # Desktop requests arrive exclusively over the worker pipe. Local web
        # requests require a custom header, a loopback Host and a trusted origin.
        local = str(request.base_url).rstrip("/")
        if not desktop and (
            request.url.hostname not in ("127.0.0.1", "localhost", "::1")
            or not request.client or request.client.host not in ("127.0.0.1", "::1")
            or request.headers.get("origin", local) not in {*ALLOWED_ORIGINS, local}
            or request.headers.get("x-aion-local") != "1"
        ):
            return JSONResponse({"detail": "Open Aion locally."}, status_code=403)
        from . import explore, organize, sources

        try:
            _, vault = state.current()
            action = request.path_params["action"]
            area = request.url.path.split("/")[2]
            limits = {"sources": 32 * 1024 * 1024, "explore": 4 * 1024 * 1024}
            body = await _parse_json(request, limits.get(area, 65536))
            if area == "live":
                if action not in {"start", "stop", "status"}:
                    raise MemoryFormatError("Unknown recording action.")
                with receiver.lock:
                    if state.current()[1] is not vault:
                        raise MemoryFormatError("Vault changed. Try again.")
                    result: object = receiver.control(vault, action)
            else:
                handler = {"explore": explore.dashboard, "organize": organize.handle,
                           "sources": sources.handle}[area]
                result = await run_in_threadpool(handler, vault, action, body)
            if state.current()[1] is not vault:
                return JSONResponse({"detail": "Vault changed. Retry."}, status_code=409)
            return JSONResponse(result, headers={"Cache-Control": "no-store"})
        except Exception as exc:
            return _error_response(exc)

    async def private_data(request: Request) -> Response:
        # Only the installed app's single-request pipe mounts these routes.
        from . import imports

        nonlocal history_session

        try:
            _, vault = state.current()
            operation = request.url.path.rsplit("/", 1)[-1]
            body = await _parse_json(request, 6 * 1024 * 1024 if operation == "preview" else 8192)
            if state.current()[1] is not vault:
                return JSONResponse({"detail": "Vault changed. Retry."}, status_code=409)
            if operation == "history":
                result = history.handle(vault, body, session=history_session)
            elif operation == "settings":
                setting = EnabledRequest.model_validate(body)
                history.set_enabled(vault, setting.enabled)
                history_session = uuid4().hex
                result = {"enabled": setting.enabled}
            elif operation == "preview":
                result = imports.preview(body)
            elif isinstance(vault, SharedVault):
                result = imports.promote(vault, body)
            else:
                raise MemoryFormatError("Select the shared vault to promote a fact.")
            return JSONResponse(result, headers={"Cache-Control": "no-store"})
        except ValidationError:
            return JSONResponse({"detail": "Invalid private request."}, status_code=400)
        except Exception as exc:
            return _error_response(exc)

    async def list_memories(request: Request) -> Response:
        try:
            params = request.query_params
            q = params.get("q", "").strip()
            raw_type = params.get("type", "").strip()
            kind: Kind | None = None
            if raw_type:
                if raw_type not in ("core", "entity", "episodic"):
                    raise MemoryFormatError("type must be one of: core, entity, episodic.")
                kind = raw_type  # type: ignore[assignment]
            raw_tag = params.get("tag", "").strip()
            tag = raw_tag if raw_tag else None
            raw_assistant = params.get("assistant", "").strip()
            assistant_filter = raw_assistant.casefold() if raw_assistant else None
            raw_limit = params.get("limit", "50").strip() or "50"
            try:
                limit = int(raw_limit)
            except ValueError as exc:
                raise MemoryFormatError("limit must be an integer between 1 and 200.") from exc
            if not 1 <= limit <= 200:
                raise MemoryFormatError("limit must be between 1 and 200.")

            mode, vault = state.current()
            items: list[dict[str, Any]] = []

            if q:
                hits = vault.search_memories(q, type=kind, tag=tag)
                scanned = {note.path: (note, mt) for note, mt in vault._scan(kind)}
                for hit in hits:
                    entry = scanned.get(hit.path)
                    if entry is None:
                        continue
                    note, mtime_ns = entry
                    display_title, assistant, updated_by, project = note_details(note, mode)
                    if assistant_filter is not None and (
                        assistant is None or assistant.casefold() != assistant_filter
                    ):
                        continue
                    items.append(
                        {
                            "path": hit.path,
                            "title": hit.title,
                            "display_title": display_title,
                            "metadata": hit.metadata.model_dump(mode="json"),
                            "assistant": assistant,
                            "updated_by": updated_by,
                            "project": project,
                            "score": hit.score,
                            "snippet": hit.snippet,
                            "mtime": _format_mtime(mtime_ns),
                        }
                    )
                    if len(items) >= limit:
                        break
            else:
                wanted_tag = tag_name(tag) if tag is not None else None
                candidates: list[tuple[Note, int, str, str | None, str | None, str | None]] = []
                scope = knowledge.Scope(type=kind, tag=wanted_tag)
                for row in knowledge._snapshot(vault, scope):
                    note, mtime_ns = row.note, row.mtime
                    display_title, assistant, updated_by, project = note_details(note, mode)
                    if assistant_filter is not None and (
                        assistant is None or assistant.casefold() != assistant_filter
                    ):
                        continue
                    candidates.append(
                        (note, mtime_ns, display_title, assistant, updated_by, project)
                    )
                candidates.sort(key=lambda row: (-row[1], row[0].path))
                for note, mtime_ns, display_title, assistant, updated_by, project in candidates[
                    :limit
                ]:
                    items.append(
                        {
                            "path": note.path,
                            "title": note.title,
                            "display_title": display_title,
                            "metadata": note.metadata.model_dump(mode="json"),
                            "assistant": assistant,
                            "updated_by": updated_by,
                            "project": project,
                            "score": 0,
                            "snippet": _snippet(note.content),
                            "mtime": _format_mtime(mtime_ns),
                        }
                    )
                if params.get("include_nodes") == "1":
                    if desktop and not (kind or wanted_tag or assistant_filter):
                        await run_in_threadpool(project_files.refresh, vault)
                    # The brain covers the full vault even when the activity feed is capped.
                    # Edits change recency, but should not rearrange the brain.
                    candidates.sort(key=lambda row: (row[0].metadata.created, row[0].path))
                    nodes = memory_nodes(
                        [(note, title) for note, _, title, *_ in candidates],
                        vault.root.name,
                        OVERVIEWS if mode == "shared" else set(),
                    )
                    return JSONResponse({
                        "items": items, "nodes": nodes,
                        "auto_memory": isinstance(vault, SharedVault) and automatic.enabled(vault),
                    })

            return JSONResponse({"items": items})
        except Exception as exc:
            return _error_response(exc)

    async def get_note(request: Request) -> Response:
        try:
            path = request.query_params.get("path", "").strip()
            if not path:
                raise MemoryFormatError("Query parameter 'path' is required.")
            mode, vault = state.current()
            note = vault.read_memory(path)
            return JSONResponse(_note_payload(note, mode, vault))
        except Exception as exc:
            return _error_response(exc)

    async def save_note(request: Request) -> Response:
        try:
            body = SaveMemoryRequest.model_validate(await _parse_json(request))
            mode, vault = state.current()
            assistant = (body.assistant or "Antigravity").strip() or "Antigravity"
            if assistant not in WRITERS:
                raise MemoryFormatError(
                    f"assistant must be one of: {', '.join(WRITERS)}."
                )
            if isinstance(vault, SharedVault):
                writer = SharedVault(vault.root, assistant)
                summary = writer.save_memory(
                    body.title,
                    body.content,
                    body.type,
                    body.importance,
                    body.tags,
                    body.links,
                    body.project,
                )
            else:
                summary = vault.save_memory(
                    body.title,
                    body.content,
                    body.type,
                    body.importance,
                    body.tags,
                    body.links,
                )
            note = vault.read_memory(summary.path)
            return JSONResponse(_note_payload(note, mode, vault))
        except Exception as exc:
            return _error_response(exc)

    async def list_overviews(request: Request) -> Response:
        try:
            _, vault = state.current()
            if not isinstance(vault, SharedVault):
                return JSONResponse({"items": []})
            items = [
                _read_overview_record(vault, name)
                for name in _existing_overviews(vault, LIST_OVERVIEW_ORDER)
            ]
            return JSONResponse({"items": items})
        except Exception as exc:
            return _error_response(exc)

    async def update_overview(request: Request) -> Response:
        try:
            name = request.path_params["name"]
            _, vault = state.current()
            if not isinstance(vault, SharedVault):
                raise MemoryFormatError("Overview editing is only available in shared mode.")
            if name not in OVERVIEWS:
                raise MemoryFormatError(f"Unknown overview file: {name}")
            body = OverviewUpdateRequest.model_validate(await _parse_json(request))
            record = _write_overview_record(vault, name, body.content)
            return JSONResponse(record)
        except Exception as exc:
            return _error_response(exc)

    async def get_context_pack(request: Request) -> Response:
        try:
            return JSONResponse(_compile_context_pack(state))
        except Exception as exc:
            return _error_response(exc)

    async def get_mcp_configs(request: Request) -> Response:
        try:
            mode, vault = state.current()
            configs = {
                assistant: {
                    "mcpServers": {
                        "aion-memory": {
                            "command": sys.executable,
                            "args": ["-m", "aion_memory"],
                            "env": (
                                {
                                    "OBSIDIAN_VAULT_PATH": str(vault.root),
                                    "AION_ASSISTANT": assistant,
                                }
                                if mode == "shared"
                                else {"OBSIDIAN_VAULT_PATH": str(vault.root)}
                            ),
                        }
                    }
                }
                for assistant in ASSISTANTS
            }
            return JSONResponse(
                {
                    "vault_path": str(vault.root),
                    "mode": mode,
                    "configs": configs,
                }
            )
        except Exception as exc:
            return _error_response(exc)

    async def projects(request: Request) -> Response:
        # Browser control requests must come from the local Aion UI. The desktop
        # transport is private ASGI over stdio and does not forward Origin.
        if not desktop and (
            request.url.hostname not in ("127.0.0.1", "localhost", "::1")
            or not request.client or request.client.host not in ("127.0.0.1", "::1")
            or request.headers.get("x-aion-team") != "1"
            or request.headers.get("origin", str(request.base_url).rstrip("/"))
            != str(request.base_url).rstrip("/")
        ):
            return JSONResponse({"detail": "Local Aion access required."}, status_code=403)
        try:
            if request.method == "GET":
                return JSONResponse({"online": team_store.runner_online(), "jobs": team_store.jobs()},
                                    headers={"Cache-Control": "no-store"})
            data = await _parse_json(request)
            if "action" in data:
                if data["action"] not in ("pause","resume","stop") or not isinstance(data.get("key"),str):
                    raise ValueError("Invalid team action.")
                return JSONResponse(team_store.control(data["key"], data["action"]))
            spec = team_store.Request.model_validate(data)
            if spec.inputs:
                raise ValueError("Use the shared MCP tool to select existing files.")
            return JSONResponse(team_store.start(spec,state.vault.root).public(),status_code=202)
        except ValidationError as exc:
            return _error_response(exc)
        except ValueError as exc:
            return JSONResponse({"detail":str(exc)},status_code=400)
        except Exception as exc:
            return _error_response(exc)

    async def get_cortex_artwork(request: Request) -> Response:
        try:
            _validate_entry(artwork_path)
            return FileResponse(artwork_path, media_type="image/png")
        except Exception as exc:
            return _error_response(exc)

    async def spa_fallback(request: Request) -> Response:
        req_path = request.path_params.get("path", "")
        if req_path == "api" or req_path.startswith("api/"):
            return JSONResponse({"detail": "Not found."}, status_code=404)
        resolved_dist = dist_dir.resolve()
        index_file = resolved_dist / "index.html"
        if resolved_dist.is_dir() and index_file.is_file():
            if req_path:
                candidate = (resolved_dist / req_path).resolve()
                if candidate.is_relative_to(resolved_dist) and candidate.is_file():
                    return FileResponse(candidate)
            return FileResponse(index_file)
        return JSONResponse({"detail": "Not found."}, status_code=404)

    async def handle_404(request: Request, exc: Exception) -> Response:
        return JSONResponse({"detail": "Not found."}, status_code=404)

    routes: list[Route | Mount] = [
        Route("/api/explore/{action}", workspace, methods=["POST"]),
        Route("/api/sources/{action}", workspace, methods=["POST"]),
        Route("/api/organize/{action}", workspace, methods=["POST"]),
        Route("/api/live/{action}", workspace, methods=["POST"]),
        Route("/api/knowledge/{action}", discover, methods=["POST"]),
        Route("/api/team", projects, methods=["GET","POST"]),
        Route("/api/status", get_status, methods=["GET"]),
        Route("/api/vault/switch", switch_vault, methods=["POST"]),
        Route("/api/auto-memory", set_auto_memory, methods=["PUT"]),
        Route("/api/memories", list_memories, methods=["GET"]),
        Route("/api/memories", save_note, methods=["POST"]),
        Route("/api/memories/note", get_note, methods=["GET"]),
        Route("/api/overviews", list_overviews, methods=["GET"]),
        Route("/api/overviews/{name}", update_overview, methods=["PUT"]),
        Route("/api/context-pack", get_context_pack, methods=["GET"]),
        Route("/api/mcp-configs", get_mcp_configs, methods=["GET"]),
        Route("/api/cortex-artwork", get_cortex_artwork, methods=["GET"]),
    ]

    # Deliberate paste is local to the packaged app. Never mount this route
    # on the HTTP server used by browsers.
    if desktop:
        routes.append(Route("/api/desktop/capture", capture_desktop_fact, methods=["POST"]))
        routes.append(Route("/api/desktop/history", private_data, methods=["POST"]))
        routes.append(Route("/api/desktop/history/settings", private_data, methods=["POST"]))
        routes.append(Route("/api/desktop/import/preview", private_data, methods=["POST"]))
        routes.append(Route("/api/desktop/import/promote", private_data, methods=["POST"]))

    assets_dir = dist_dir / "assets"
    if assets_dir.is_dir():
        routes.append(Mount("/assets", app=StaticFiles(directory=str(assets_dir)), name="assets"))

    routes.append(Route("/{path:path}", spa_fallback, methods=["GET"]))

    return Starlette(
        routes=routes,
        middleware=[
            Middleware(
                CORSMiddleware,
                allow_origins=ALLOWED_ORIGINS,
                allow_methods=["*"],
                allow_headers=["*"],
            )
        ],
        exception_handlers={404: handle_404},
    )


def main() -> None:
    parser = argparse.ArgumentParser(description="Run the Aion Memory local web server.")
    parser.add_argument("--host", default="127.0.0.1", help="Host interface to bind.")
    parser.add_argument("--port", type=int, default=8787, help="Port number to bind.")
    parser.add_argument(
        "--vault",
        default=None,
        help="Optional path to an Obsidian vault or shared AI Memory directory.",
    )
    args = parser.parse_args()
    try:
        app = create_app(vault_path=Path(args.vault) if args.vault else None)
    except (OSError, ValueError) as exc:
        print(f"Aion web startup failed: {exc}", file=sys.stderr)
        raise SystemExit(2) from None
    uvicorn.run(app, host=args.host, port=args.port, log_level="info")


if __name__ == "__main__":
    main()
