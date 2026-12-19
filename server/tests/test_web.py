"""ASGI tests for the Aion Memory local web API."""

from __future__ import annotations

import asyncio
import json
import os
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urlencode

import pytest
from filelock import FileLock, Timeout
from starlette.types import ASGIApp, Message, Scope

from aion_memory.automatic import SETTING, Candidate, capture
from aion_memory.shared import ASSISTANTS, SharedVault
from aion_memory.store import Vault
from aion_memory.web import create_app

REPO_ROOT = Path(__file__).resolve().parents[2]
REAL_ARTWORK = REPO_ROOT / "vault" / "00_System" / "Aion cortex.png"


async def _call_asgi(
    app: ASGIApp,
    method: str,
    path: str,
    *,
    query: str = "",
    body: bytes = b"",
    headers: dict[str, str] | None = None,
) -> tuple[int, dict[str, str], bytes]:
    raw_headers: list[tuple[bytes, bytes]] = [(b"host", b"127.0.0.1:8787")]
    if headers:
        for key, value in headers.items():
            raw_headers.append((key.lower().encode("latin-1"), value.encode("latin-1")))
    if body and not any(k == b"content-type" for k, _ in raw_headers):
        raw_headers.append((b"content-type", b"application/json"))

    scope: Scope = {
        "type": "http",
        "asgi": {"version": "3.0", "spec_version": "2.3"},
        "http_version": "1.1",
        "method": method.upper(),
        "scheme": "http",
        "path": unquote(path),
        "raw_path": path.encode("ascii"),
        "query_string": query.encode("utf-8"),
        "headers": raw_headers,
        "client": ("127.0.0.1", 50000),
        "server": ("127.0.0.1", 8787),
    }

    done = asyncio.Event()
    sent_once = False

    async def receive() -> Message:
        nonlocal sent_once
        if not sent_once:
            sent_once = True
            return {"type": "http.request", "body": body, "more_body": False}
        await done.wait()
        return {"type": "http.disconnect"}

    status = 500
    resp_headers: dict[str, str] = {}
    chunks: list[bytes] = []

    async def send(message: Message) -> None:
        nonlocal status, resp_headers
        if message["type"] == "http.response.start":
            status = int(message["status"])
            resp_headers = {
                k.decode("latin-1").lower(): v.decode("latin-1")
                for k, v in message.get("headers", [])
            }
        elif message["type"] == "http.response.body":
            chunks.append(bytes(message.get("body", b"")))
            if not message.get("more_body", False):
                done.set()

    try:
        await app(scope, receive, send)
    finally:
        done.set()
    return status, resp_headers, b"".join(chunks)


def request_raw(
    app: ASGIApp,
    method: str,
    path: str,
    *,
    query: str = "",
    json_body: Any = None,
    raw_body: bytes | None = None,
    headers: dict[str, str] | None = None,
) -> tuple[int, dict[str, str], bytes]:
    body = raw_body if raw_body is not None else (
        json.dumps(json_body).encode("utf-8") if json_body is not None else b""
    )
    return asyncio.run(
        _call_asgi(app, method, path, query=query, body=body, headers=headers)
    )


def request_json(
    app: ASGIApp,
    method: str,
    path: str,
    *,
    query: str = "",
    json_body: Any = None,
    raw_body: bytes | None = None,
) -> tuple[int, dict[str, Any]]:
    status, _, data = request_raw(
        app, method, path, query=query, json_body=json_body, raw_body=raw_body
    )
    return status, json.loads(data.decode("utf-8"))


@pytest.fixture
def dual_vaults(tmp_path: Path) -> tuple[Path, Path]:
    shared = tmp_path / "AI Memory"
    (shared / "Memories").mkdir(parents=True)
    (shared / "Sessions").mkdir()
    (shared / "Memory Index.md").write_text(
        "---\ntags: [index]\n---\n\n# Memory Index\n\nShared hub index.\n",
        encoding="utf-8",
    )
    (shared / "About Me.md").write_text(
        "---\ntype: core\n---\n\n# About Me\n\nBuilder working across multiple assistants.\n",
        encoding="utf-8",
    )
    (shared / "Rules & Instructions.md").write_text(
        "# Rules & Instructions\n\nAlways cite exact file paths.\n",
        encoding="utf-8",
    )

    codex = SharedVault(shared, "Codex")
    claude = SharedVault(shared, "Claude")
    gemini = SharedVault(shared, "Gemini")

    n1 = codex.save_memory(
        "Core standard",
        "Lead with decisions and verify with tests.",
        "core",
        "high",
        ["rules"],
        [],
        project="Aion",
    )
    n2 = claude.save_memory(
        "Cortex project",
        "Interactive 3D cortex centerpiece.",
        "entity",
        "high",
        ["active", "project"],
        [],
        project="Aion",
    )
    n3 = claude.save_memory(
        "Reference tool",
        "Supporting entity without project tag.",
        "entity",
        "low",
        ["active"],
        [],
    )
    s_paths: list[str] = []
    for idx in range(6):
        s = gemini.save_memory(
            f"Session {idx}",
            f"Outcome for session {idx}.",
            "episodic",
            "medium",
            ["handoff"],
            [],
        )
        s_paths.append(s.path)

    # Set deterministic mtimes so ordering assertions are unambiguous.
    base_ts = 1700000000
    for offset, rel in enumerate([n1.path, n2.path, n3.path, *s_paths]):
        os.utime(shared / rel, (base_ts + offset * 10, base_ts + offset * 10))

    standalone = tmp_path / "standalone_vault"
    standalone.mkdir()
    sv = Vault(standalone)
    sv.save_memory("Local Rule", "Keep files clean.", "core", "high", ["workflow"], [])
    sv.save_memory("Local Project", "Active local project.", "entity", "medium", ["active", "project"], [])
    sv.save_memory("Local Log", "Standalone session decision.", "episodic", "low", ["decision"], [])

    return shared, standalone


def test_auto_memory_setting_and_live_graph(dual_vaults: tuple[Path, Path]) -> None:
    shared, starter = dual_vaults
    app = create_app(shared_path=shared, standalone_path=starter)
    writer = SharedVault(shared, "Antigravity")
    event = Candidate(title="Presentation style", project="Aion", category="preference",
                      fact="Prefer concise summaries with an example.")
    route = "/api/auto-memory"
    assert request_json(app, "GET", "/api/status")[1]["auto_memory"] is False
    assert request_json(app, "PUT", route, json_body={"enabled": "false"})[0] == 400
    assert request_json(app, "PUT", route, json_body={"enabled": True})[1]["auto_memory"]
    note = capture(writer, event)
    assert note.status == "created"
    graph = request_json(app, "GET", "/api/memories", query="include_nodes=1")[1]
    assert graph["auto_memory"] is True
    node = next(n for n in graph["nodes"] if n["path"] == note.path)
    assert len(node["links"]) == 1 and node["links"][0].endswith("Cortex project.md")
    assert request_json(app, "PUT", route, json_body={"enabled": False})[0] == 200
    assert capture(writer, event).status == "paused"
    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    assert request_json(app, "PUT", route, json_body={"enabled": True})[0] == 400
    assert not (starter / SETTING).exists()


def test_desktop_import_is_not_an_http_endpoint(dual_vaults: tuple[Path, Path]) -> None:
    shared, _ = dual_vaults
    app = create_app(shared_path=shared)
    assert not request_json(app, "GET", "/api/status")[1]["desktop_capture"]
    assert request_raw(app, "POST", "/api/desktop/capture", json_body={})[0] in (404, 405)


def test_auto_detect_from_plugin_and_switch(dual_vaults: tuple[Path, Path], tmp_path: Path) -> None:
    shared, standalone = dual_vaults
    plugin_data = tmp_path / "data.json"
    plugin_data.write_text(json.dumps({"folder": str(shared)}), encoding="utf-8")

    # Override DEFAULT_STANDALONE via explicit standalone_path=None test using monkeypatch
    import aion_memory.web as web_mod

    orig_default = web_mod.DEFAULT_STANDALONE
    web_mod.DEFAULT_STANDALONE = standalone
    try:
        app = create_app(plugin_data_path=plugin_data, artwork_path=REAL_ARTWORK)
    finally:
        web_mod.DEFAULT_STANDALONE = orig_default

    status, payload = request_json(app, "GET", "/api/status")
    assert status == 200
    assert payload["mode"] == "shared"
    assert payload["vault_path"] == str(shared.resolve())
    assert payload["available_modes"] == ["shared", "standalone"]
    assert payload["assistants"] == list(ASSISTANTS)
    assert payload["counts"] == {
        "total": 9,
        "core": 1,
        "entity": 2,
        "episodic": 6,
        "high_priority": 1,
        "active_projects": 1,
    }
    assert payload["overviews"] == [
        "Memory Index.md",
        "About Me.md",
        "Rules & Instructions.md",
    ]

    status, switched = request_json(
        app, "POST", "/api/vault/switch", json_body={"mode": "standalone"}
    )
    assert status == 200
    assert switched["mode"] == "standalone"
    assert switched["vault_path"] == str(standalone.resolve())
    assert switched["overviews"] == []
    assert switched["counts"] == {
        "total": 3,
        "core": 1,
        "entity": 1,
        "episodic": 1,
        "high_priority": 1,
        "active_projects": 1,
    }

    status, back = request_json(
        app, "POST", "/api/vault/switch", json_body={"mode": "shared"}
    )
    assert status == 200
    assert back["mode"] == "shared"


def test_switch_unavailable_mode_and_bad_body(dual_vaults: tuple[Path, Path], tmp_path: Path) -> None:
    _, standalone = dual_vaults
    app = create_app(
        standalone_path=standalone,
        shared_path=None,
        plugin_data_path=tmp_path / "missing.json",
        artwork_path=REAL_ARTWORK,
    )
    status, payload = request_json(app, "GET", "/api/status")
    assert status == 200
    assert payload["mode"] == "standalone"
    assert payload["available_modes"] == ["standalone"]

    status, err = request_json(app, "POST", "/api/vault/switch", json_body={"mode": "shared"})
    assert status == 400
    assert "not available" in err["detail"]

    status, bad_json = request_json(app, "POST", "/api/vault/switch", raw_body=b"{not json")
    assert status == 400
    assert "Invalid JSON" in bad_json["detail"]


def test_memories_list_search_and_filters(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone, artwork_path=REAL_ARTWORK)

    # Empty q: descending mtime, snippet present, prefix stripped in display_title
    status, listed = request_json(app, "GET", "/api/memories", query="limit=50")
    assert status == 200
    items = listed["items"]
    assert len(items) == 9
    assert items[0]["display_title"] == "Session 5"
    assert items[0]["assistant"] == "Gemini"
    assert items[0]["score"] == 0
    assert "Outcome for session 5" in items[0]["snippet"]
    assert "T" in items[0]["mtime"]

    # Case-insensitive assistant filter
    status, codex_only = request_json(app, "GET", "/api/memories", query="assistant=codex")
    assert status == 200
    assert len(codex_only["items"]) == 1
    assert codex_only["items"][0]["display_title"] == "Core standard"
    assert codex_only["items"][0]["project"] == "Aion"

    # Search with q, type, tag
    status, hits = request_json(
        app, "GET", "/api/memories", query="q=cortex&type=entity&tag=project"
    )
    assert status == 200
    assert len(hits["items"]) == 1
    assert hits["items"][0]["display_title"] == "Cortex project"
    assert hits["items"][0]["score"] > 0

    # Limit validation
    status, _ = request_json(app, "GET", "/api/memories", query="limit=0")
    assert status == 400
    status, _ = request_json(app, "GET", "/api/memories", query="limit=201")
    assert status == 400


def test_brain_nodes_map_to_current_vault_notes(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone)

    def workspace() -> dict[str, Any]:
        status, data = request_json(app, "GET", "/api/memories", query="limit=2&include_nodes=1")
        assert status == 200
        assert len(data["items"]) == 2
        return data

    nodes = workspace()["nodes"]
    assert len(nodes) == len({node["path"] for node in nodes}) == 9
    for node in nodes:
        assert node["path"].startswith(("Memories/", "Sessions/"))
        status, note = request_json(
            app, "GET", "/api/memories/note", query=urlencode({"path": node["path"]})
        )
        assert status == 200
        assert node == {"path": note["path"], "title": note["display_title"], "links": []}
    assert any(node["title"] == "Session 5" for node in nodes)

    # An edit changes recency but not which note each point represents.
    changed = shared / nodes[0]["path"]
    os.utime(changed)
    data = workspace()
    assert data["items"][0]["path"] == nodes[0]["path"]
    assert data["nodes"] == nodes
    changed.unlink()
    assert workspace()["nodes"] == nodes[1:]

    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    assert {n["title"] for n in workspace()["nodes"]} == {"Local Rule", "Local Project", "Local Log"}


def test_brain_nodes_exceed_summary_limit(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    for index in range(200):
        (shared / "Sessions" / f"2026-01-01 - Codex - Test {index}.md").write_text(
            f"---\ndate: 2026-01-01\nassistant: Codex\n---\n\n# Test {index}\n", encoding="utf-8"
        )
    app = create_app(shared_path=shared, standalone_path=standalone)
    source = shared / "Sessions" / "2026-01-01 - Codex - Test 0.md"
    with source.open("a", encoding="utf-8") as file:
        file.write("\n[[Core standard]]\n")
    status, data = request_json(app, "GET", "/api/memories", query="limit=80&include_nodes=1")
    assert status == 200
    assert len(data["items"]) == 80
    assert len({n["path"] for n in data["nodes"]}) == 209
    by_title = {n["title"]: n for n in data["nodes"]}
    target = by_title["Core standard"]["path"]
    assert target not in {item["path"] for item in data["items"]}
    assert by_title["Test 0"]["links"] == [target]


def test_brain_links_follow_real_references_and_edits(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone)

    def graph() -> dict[str, dict[str, Any]]:
        status, data = request_json(app, "GET", "/api/memories", query="include_nodes=1")
        assert status == 200
        return {node["title"]: node for node in data["nodes"]}

    before = graph()
    rule = before["Core standard"]["path"]
    project = before["Cortex project"]["path"]
    log = before["Session 1"]["path"]
    source = shared / log
    original = source.read_text(encoding="utf-8")
    source.write_text(
        original
        + f"\n[[{Path(rule).stem}#Details|the rule]] and [[AI Memory/{rule}]]\n"
        + f"![[{project}#^block]] and [[CORTEX PROJECT|again]]\n"
        + "[reference](../" + before["Reference tool"]["path"].replace(" ", "%20") + ")\n"
        + "[[Projects]] [[Session 1]] [[Missing]] [[#here]] [[../../Session 5]]\n"
        + "`[[Session 2]]` \\[[Session 2]] <!-- [[Session 2]] --> %% [[Session 2]] %%\n"
        + "```md\n[[Session 3]]\n```\n~~~\n[[Session 4]]\n~~~\n"
        + "[external](https://example.org/" + project + ")\n",
        encoding="utf-8",
    )
    linked = graph()
    assert linked["Session 1"]["links"] == sorted([rule, project, before["Reference tool"]["path"]])
    assert linked["Core standard"]["links"] == []

    # A backlink exists only if the other Markdown file has an actual reference.
    with (shared / rule).open("a", encoding="utf-8") as file:
        file.write(f"\n[[{log}]]\n")
    assert graph()["Core standard"]["links"] == [log]
    source.write_text(original, encoding="utf-8")
    assert graph()["Session 1"]["links"] == []
    source.unlink()
    assert graph()["Core standard"]["links"] == []

    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    local = graph()
    with (standalone / local["Local Rule"]["path"]).open("a", encoding="utf-8") as file:
        file.write("\n[[Local Project]] [[Local Project|another]] [[Core standard]]\n")
    assert graph()["Local Rule"]["links"] == [local["Local Project"]["path"]]


def test_ambiguous_short_links_are_not_guessed(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    other = SharedVault(shared, "Codex").save_memory(
        "Session 2", "Different session.", "episodic", "medium", [], []
    )
    source = shared / "Sessions" / "2026-01-01 - Codex - Links.md"
    source.write_text("[[Session 2]]", encoding="utf-8")
    app = create_app(shared_path=shared, standalone_path=standalone)
    for expected in ([], [other.path]):
        _, data = request_json(app, "GET", "/api/memories", query="include_nodes=1")
        assert next(n for n in data["nodes"] if n["title"] == "Links")["links"] == expected
        source.write_text(f"[[{other.path}]]", encoding="utf-8")


def test_get_note_save_note_and_traversal(dual_vaults: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone, artwork_path=REAL_ARTWORK)

    # Create note via POST /api/memories
    status, created = request_json(
        app,
        "POST",
        "/api/memories",
        json_body={
            "title": "API Guidelines",
            "content": "Keep routes clean and strictly typed.",
            "type": "core",
            "importance": "high",
            "tags": ["api", "python"],
            "links": ["Core standard"],
            "project": "Aion Hub",
            "assistant": "Codex",
        },
    )
    assert status == 200
    assert created["display_title"] == "API Guidelines"
    assert created["assistant"] == "Codex"
    assert created["updated_by"] is None
    assert created["project"] == "Aion Hub"
    assert created["is_overview"] is False
    assert "Keep routes clean" in created["content"]

    # Update by Antigravity -> sets updated_by
    status, updated = request_json(
        app,
        "POST",
        "/api/memories",
        json_body={
            "title": "API Guidelines",
            "content": "Keep routes clean, strictly typed, and tested.",
            "type": "core",
            "importance": "high",
            "tags": ["api", "python"],
            "links": [],
            "project": "Aion Hub",
            "assistant": "Antigravity",
        },
    )
    assert status == 200
    assert updated["path"] == created["path"]
    assert updated["metadata"]["id"] == created["metadata"]["id"]
    assert updated["assistant"] == "Codex"
    assert updated["updated_by"] == "Antigravity"

    # Read note via GET /api/memories/note
    status, fetched = request_json(
        app, "GET", "/api/memories/note", query=f"path={created['path']}"
    )
    assert status == 200
    assert fetched["markdown"] == updated["markdown"]

    # Read overview via GET /api/memories/note
    status, overview = request_json(
        app, "GET", "/api/memories/note", query="path=About%20Me.md"
    )
    assert status == 200
    assert overview["is_overview"] is True

    # Missing note -> 404
    status, _ = request_json(
        app, "GET", "/api/memories/note", query="path=Memories/Missing.md"
    )
    assert status == 404

    # Traversal / unsafe paths -> 400
    for bad_path in [
        "../outside.md",
        "00_System/Dashboard.md",
        ".obsidian/app.json",
        "Memories/..\\secret.md",
        "Memories/NUL.md",
        "",
    ]:
        status, _ = request_json(app, "GET", "/api/memories/note", query=f"path={bad_path}")
        assert status == 400

    # Invalid assistant -> 400
    status, _ = request_json(
        app,
        "POST",
        "/api/memories",
        json_body={
            "title": "Bad",
            "content": "Body",
            "type": "core",
            "assistant": "UnknownBot",
        },
    )
    assert status == 400

    # Lock timeout -> 409
    def raise_timeout(self: FileLock, *args: Any, **kwargs: Any) -> Any:
        raise Timeout(str(shared / ".aion.lock"))

    monkeypatch.setattr(FileLock, "acquire", raise_timeout)
    status, lock_err = request_json(
        app,
        "POST",
        "/api/memories",
        json_body={"title": "Locked", "content": "Body", "type": "core"},
    )
    assert status == 409
    assert "busy" in lock_err["detail"]


def test_overviews_read_and_atomic_put(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone, artwork_path=REAL_ARTWORK)

    status, listed = request_json(app, "GET", "/api/overviews")
    assert status == 200
    assert [item["name"] for item in listed["items"]] == [
        "About Me.md",
        "Rules & Instructions.md",
        "Memory Index.md",
    ]

    # Preserve existing frontmatter when submitted content has none
    status, saved = request_json(
        app,
        "PUT",
        "/api/overviews/About%20Me.md",
        json_body={"content": "# About Me\n\nUpdated bio content."},
    )
    assert status == 200
    assert saved["name"] == "About Me.md"
    assert saved["title"] == "About Me"
    assert saved["content"] == "# About Me\n\nUpdated bio content."
    raw_disk = (shared / "About Me.md").read_text(encoding="utf-8")
    assert raw_disk.startswith("---\ntype: core\n---\n\n# About Me\n\nUpdated bio content.")

    # File without frontmatter remains without frontmatter
    status, saved_rules = request_json(
        app,
        "PUT",
        "/api/overviews/Rules%20%26%20Instructions.md",
        json_body={"content": "# Rules & Instructions\n\nBe concise."},
    )
    assert status == 200
    assert (shared / "Rules & Instructions.md").read_text(encoding="utf-8") == (
        "# Rules & Instructions\n\nBe concise.\n"
    )

    # Validation errors & missing overview
    status, _ = request_json(
        app, "PUT", "/api/overviews/Unknown.md", json_body={"content": "Nope"}
    )
    assert status == 400
    status, _ = request_json(
        app, "PUT", "/api/overviews/About%20Me.md", json_body={"content": "   "}
    )
    assert status == 400
    status, _ = request_json(
        app, "PUT", "/api/overviews/About%20Me.md", json_body={"content": "bad\x00byte"}
    )
    assert status == 400
    status, _ = request_json(
        app, "PUT", "/api/overviews/Projects.md", json_body={"content": "# Projects"}
    )
    assert status == 404

    # Standalone mode disables overview editing and returns empty list
    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    status, standalone_overviews = request_json(app, "GET", "/api/overviews")
    assert status == 200
    assert standalone_overviews == {"items": []}
    status, _ = request_json(
        app, "PUT", "/api/overviews/About%20Me.md", json_body={"content": "Nope"}
    )
    assert status == 400


def test_context_pack_and_mcp_configs(dual_vaults: tuple[Path, Path]) -> None:
    shared, standalone = dual_vaults
    app = create_app(shared_path=shared, standalone_path=standalone, artwork_path=REAL_ARTWORK)

    status, pack = request_json(app, "GET", "/api/context-pack")
    assert status == 200
    assert pack["char_count"] == len(pack["markdown"])
    assert pack["token_estimate"] > 0
    assert "About Me" in pack["markdown"]
    assert "Rules & Instructions" in pack["markdown"]
    assert "Core standard" in pack["markdown"]
    assert "Cortex project" in pack["markdown"]
    # Recent 5 sessions max
    session_sec = next(s for s in pack["sections"] if s["id"] == "recent_sessions")
    assert session_sec["count"] == 5

    status, mcp_shared = request_json(app, "GET", "/api/mcp-configs")
    assert status == 200
    assert mcp_shared["mode"] == "shared"
    assert set(mcp_shared["configs"]) == set(ASSISTANTS)
    assert mcp_shared["configs"]["Codex"]["mcpServers"]["aion-memory"]["env"]["AION_ASSISTANT"] == "Codex"

    # Switch to standalone and verify both endpoints
    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    status, standalone_pack = request_json(app, "GET", "/api/context-pack")
    assert status == 200
    assert "Local Rule" in standalone_pack["markdown"]
    assert "Local Project" in standalone_pack["markdown"]
    assert "Local Log" in standalone_pack["markdown"]

    status, mcp_standalone = request_json(app, "GET", "/api/mcp-configs")
    assert status == 200
    assert mcp_standalone["mode"] == "standalone"
    assert "AION_ASSISTANT" not in (
        mcp_standalone["configs"]["Claude"]["mcpServers"]["aion-memory"]["env"]
    )


def test_artwork_cors_and_spa_fallback(dual_vaults: tuple[Path, Path], tmp_path: Path) -> None:
    shared, standalone = dual_vaults
    dist = tmp_path / "dist"
    (dist / "assets").mkdir(parents=True)
    (dist / "index.html").write_text("<html><body>Aion SPA</body></html>", encoding="utf-8")
    (dist / "assets" / "main.js").write_text("console.log('aion');", encoding="utf-8")

    app = create_app(
        shared_path=shared,
        standalone_path=standalone,
        artwork_path=REAL_ARTWORK,
        dist_dir=dist,
    )

    # Artwork PNG streaming
    status, headers, body = request_raw(app, "GET", "/api/cortex-artwork")
    assert status == 200
    assert headers["content-type"] == "image/png"
    assert body.startswith(b"\x89PNG\r\n\x1a\n")

    # CORS headers on localhost:5173
    status, headers, _ = request_raw(
        app,
        "OPTIONS",
        "/api/status",
        headers={
            "origin": "http://localhost:5173",
            "access-control-request-method": "GET",
        },
    )
    assert status == 200
    assert headers["access-control-allow-origin"] == "http://localhost:5173"

    # Built SPA assets & fallback
    status, _, asset_body = request_raw(app, "GET", "/assets/main.js")
    assert status == 200
    assert b"console.log('aion')" in asset_body

    status, _, spa_body = request_raw(app, "GET", "/memory/cortex")
    assert status == 200
    assert b"Aion SPA" in spa_body

    # Unmatched /api/* returns 404 JSON
    status, missing_api = request_json(app, "GET", "/api/unknown-endpoint")
    assert status == 404
    assert missing_api["detail"] == "Not found."

    # Missing artwork -> 404
    app_no_art = create_app(
        shared_path=shared,
        standalone_path=standalone,
        artwork_path=tmp_path / "missing.png",
        dist_dir=tmp_path / "no_dist",
    )
    status, art_err = request_json(app_no_art, "GET", "/api/cortex-artwork")
    assert status == 404
    assert "not found" in art_err["detail"].lower()


def test_team_local_controls(dual_vaults: tuple[Path, Path], monkeypatch: pytest.MonkeyPatch) -> None:
    from aion_memory import team_store

    shared, starter = dual_vaults
    monkeypatch.setenv("LOCALAPPDATA", str(shared.parent))
    monkeypatch.setenv("AION_WORKSPACE", str(starter))
    monkeypatch.setattr(team_store, "runner_online", lambda: True)
    app = create_app(shared_path=shared, standalone_path=starter)
    headers = {"X-Aion-Team": "1", "Origin": "http://127.0.0.1:8787"}

    def post(payload: dict[str, str], origin: str = headers["Origin"]) -> tuple[int, dict[str, Any]]:
        code, _, body = asyncio.run(_call_asgi(
            app, "POST", "/api/team", body=json.dumps(payload).encode(),
            headers={**headers, "Origin": origin}
        ))
        return code, json.loads(body)

    request = {"project": "tester", "objective": "Create demo"}
    assert post(request, "https://example.org")[0] == 403
    assert asyncio.run(_call_asgi(app, "GET", "/api/team"))[0] == 403
    status, run = post(request)
    assert status == 202
    for action, state in [("pause","paused"),("resume","queued"),("stop","stopped")]:
        assert post({"key":run["id"],"action":action})[1]["state"] == state
    response = asyncio.run(_call_asgi(app, "GET", "/api/team", headers=headers))
    assert json.loads(response[2])["jobs"][0]["state"] == "stopped"
