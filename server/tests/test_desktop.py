"""Exercise the same framed requests as Aion.exe against disposable vaults."""

import asyncio
import base64
import json
from io import BytesIO
from pathlib import Path
from typing import Any
from urllib.parse import urlencode

import pytest

from aion_memory.desktop import desktop_app, serve
from aion_memory.store import Vault


def frame(method: str, path: str, payload: dict[str, Any] | None = None) -> bytes:
    body = json.dumps(payload, ensure_ascii=False).encode() if payload else b""
    return method.encode() + b"\t" + path.encode() + b"\t" + base64.b64encode(body) + b"\n"


def run_worker(vault: Path, ui: Path, requests: bytes) -> list[tuple[int, str, bytes]]:
    out = BytesIO()
    asyncio.run(serve(desktop_app(vault, None, ui), BytesIO(requests), out))
    responses = []
    for line in out.getvalue().splitlines():
        status, mime, data = line.split(b"\t")
        responses.append((int(status), mime.decode(), base64.b64decode(data)))
    return responses


def test_save_link_and_reopen_after_exit(tmp_path: Path) -> None:
    vault = Vault(tmp_path)
    vault.save_memory("Anchor", "Existing note", "core", "medium", [], [])
    create = frame(
        "POST",
        "/api/memories",
        {
            "title": "Café session",
            "content": "First line\nSecond line — 🧠",
            "type": "episodic",
            "importance": "high",
            "tags": ["desktop"],
            "links": ["Anchor"],
            "assistant": "Codex",
        },
    )
    report = frame("GET", "/api/memories?limit=1&include_nodes=1")
    result = run_worker(tmp_path, tmp_path, create + report)
    assert result[0][0] in (200, 201)
    saved = json.loads(result[0][2])
    nodes = json.loads(result[1][2])["nodes"]
    assert len(nodes) == 2
    assert next(n for n in nodes if n["path"] == saved["path"])["links"] == [
        "01_Core_Memory/Anchor.md"
    ]
    read = frame("GET", "/api/memories/note?" + urlencode({"path": saved["path"]}))
    status, mime, response = run_worker(tmp_path, tmp_path, read)[0]
    assert (status, mime) == (200, "application/json")
    assert "Second line — 🧠" in json.loads(response)["content"]


def test_bridge_rejects_non_api_and_recovers(tmp_path: Path) -> None:
    Vault(tmp_path)
    image = bytes(range(256))
    (tmp_path / "cortex.png").write_bytes(image)
    requests = b"garbage\n" + frame("GET", "https://example.org")
    requests += frame("GET", "/api/memories/note?path=../wrong.md")
    requests += frame("GET", "/api/cortex-artwork") + frame("GET", "/api/status")
    responses = run_worker(tmp_path, tmp_path, requests)
    assert [item[0] for item in responses[:3]] == [500, 500, 400]
    assert responses[3] == (200, "image/png", image)
    assert json.loads(responses[4][2])["mode"] == "standalone"


def test_refuses_unrelated_folder(tmp_path: Path) -> None:
    with pytest.raises(ValueError):
        desktop_app(tmp_path, None, tmp_path)
    assert not list(tmp_path.iterdir())


def test_desktop_facts_use_shared_gate_and_keep_author(tmp_path: Path) -> None:
    (tmp_path / "Memories").mkdir()
    (tmp_path / "Sessions").mkdir()
    (tmp_path / "Memory Index.md").write_text("# Fixture", encoding="utf-8")
    gemini = {
        "aion": "Gemini",
        "category": "project",
        "title": "Atlas",
        "project": "Atlas",
        "fact": "Atlas keeps a schedule of launch milestones.",
    }
    chatgpt = {
        "aion": "ChatGPT",
        "category": "decision",
        "title": "Date format",
        "fact": "Use UTC for every launch timestamp.",
        "project": "Atlas",
    }
    route = "/api/desktop/capture"
    requests = (
        frame("POST", route, gemini)
        + frame("PUT", "/api/auto-memory", {"enabled": True})
        + frame("POST", route, gemini)
        + frame("POST", route, chatgpt)
        + frame("POST", route, {**chatgpt, "aion": "Gemini"})
        + frame("POST", route, {**chatgpt, "fact": "My API key is never public."})
        + frame("POST", route, {**gemini, "fact": "Thanks for the help!"})
        + frame("GET", "/api/memories?include_nodes=1")
    )
    result = run_worker(tmp_path, tmp_path, requests)
    data = [json.loads(body) for _, _, body in result]
    assert [item.get("status") for item in data] == [
        "paused",
        None,
        "created",
        "created",
        "duplicate",
        "skipped",
        "skipped",
        None,
    ]
    assert data[1]["desktop_capture"]
    assert " - Gemini - " in data[2]["path"] and " - ChatGPT - " in data[3]["path"]
    assert len(data[-1]["nodes"]) == 2
    assert next(n for n in data[-1]["nodes"] if n["path"] == data[3]["path"])["links"] == [
        data[2]["path"]
    ]
    original = (tmp_path / data[3]["path"]).read_bytes()
    for invalid in (
        {"aion": "Codex"},
        {"aion": "other"},
        {"links": [data[2]["path"]]},
        {"previous_fact": chatgpt["fact"]},
        {"unexpected": True},
        {"fact": "x" * 9000},
    ):
        response = run_worker(tmp_path, tmp_path, frame("POST", route, {**chatgpt, **invalid}))
        assert response[0][0] == 400
    assert (tmp_path / data[3]["path"]).read_bytes() == original


def test_desktop_handoff_cannot_write_to_starter(tmp_path: Path) -> None:
    vault = Vault(tmp_path)
    reply = run_worker(
        tmp_path,
        tmp_path,
        frame(
            "POST",
            "/api/desktop/capture",
            {
                "aion": "Gemini",
                "category": "lesson",
                "title": "Example",
                "fact": "The example must be ignored.",
            },
        ),
    )
    assert reply[0][0] == 400 and not vault.list_recent_memories()
