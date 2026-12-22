"""Smoke-test the installed Python worker twice, using only a temporary vault."""

import asyncio
import base64
import json
import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import urlencode

from mcp import Client, StdioServerParameters

DEFAULT = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Aion"


def packet(method: str, path: str, data: dict | None = None) -> bytes:
    body = json.dumps(data, ensure_ascii=False).encode() if data else b""
    return method.encode() + b"\t" + path.encode() + b"\t" + base64.b64encode(body) + b"\n"


def run(python: Path, vault: Path, *frames: bytes) -> list[dict]:
    env = dict(os.environ, OBSIDIAN_VAULT_PATH=str(vault), AION_DESKTOP_STARTER="",
               LOCALAPPDATA=str(vault.parent / "Local"), AION_HISTORY="0")
    result = subprocess.run(
        [str(python), "-B", "-u", "-m", "aion_memory.desktop"],
        cwd=vault, env=env, input=b"".join(frames), capture_output=True, timeout=60, check=False,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    replies = []
    for line in result.stdout.splitlines():
        code, mime, encoded = line.split(b"\t")
        assert code in {b"200", b"201"} and mime == b"application/json", (code, mime)
        replies.append(json.loads(base64.b64decode(encoded)))
    assert len(replies) == len(frames)
    return replies


async def verify_capture(python: Path, vault: Path, related: str) -> None:
    params = StdioServerParameters(
        command=str(python), args=["-B", "-m", "aion_memory"],
        env={"OBSIDIAN_VAULT_PATH": str(vault), "AION_ASSISTANT": "Claude",
             "LOCALAPPDATA": str(vault.parent / "Local"), "AION_HISTORY": "0"},
    )
    async with Client(params, read_timeout_seconds=30) as client:
        async def send(fact: str) -> dict:
            result = await client.call_tool("capture_memory", {"memory": {
                "category": "preference", "title": "Comments", "fact": fact,
                "links": [related],
            }})
            assert not result.is_error and result.structured_content
            return result.structured_content

        fact = "Use sentence case in review comments."
        assert (await send(fact))["status"] == "paused"
        enabled, = run(python, vault, packet("PUT", "/api/auto-memory", {"enabled": True}))
        assert enabled["auto_memory"]
        assert (await send("Thanks for the help!"))["status"] == "skipped"
        saved = await send(fact)
        assert saved["status"] == "created" and "Claude" in saved["path"]
        assert (await send(fact))["status"] == "duplicate"
        graph, = run(python, vault, packet("GET", "/api/memories?include_nodes=1"))
        assert len(graph["nodes"]) == 3
        assert next(n for n in graph["nodes"] if n["path"] == saved["path"])["links"] == [related]
        gemini = {"aion": "Gemini", "title": "Daily builds", "category": "decision",
                  "fact": "Build nightly packages using UTC dates."}
        chat = {"aion": "ChatGPT", "title": "Headings", "category": "preference",
                "fact": "Use short headings for release summaries."}
        route = "/api/desktop/capture"
        first, next_note, repeat = run(
            python, vault, packet("POST", route, gemini), packet("POST", route, chat),
            packet("POST", route, {**gemini, "aion": "ChatGPT"}),
        )
        assert first["status"] == next_note["status"] == "created"
        assert " - Gemini - " in first["path"] and " - ChatGPT - " in next_note["path"]
        assert repeat["status"] == "duplicate"
        print("Gemini and ChatGPT desktop fact handoff and cross-client duplicates passed.")
        run(python, vault, packet("PUT", "/api/auto-memory", {"enabled": False}))
        assert (await send(fact))["status"] == "paused"
    print("Packaged MCP passed live enable, capture, filtering, deduplication, graph and pause.")


def verify(home: Path) -> None:
    python = home / "runtime/python.exe"
    with TemporaryDirectory(prefix="Aion smoke ") as directory:
        vault = Path(directory) / "AI Memory"
        (vault / "Memories").mkdir(parents=True)
        (vault / "Sessions").mkdir()
        (vault / "Memory Index.md").write_text("# Memory Index\n", encoding="utf-8")
        first = {
            "title": "Café", "content": "Private fixture", "type": "core", "importance": "high",
            "tags": ["test"], "links": [], "assistant": "Codex",
        }
        second = dict(first, title="Follow-up", type="episodic", links=["Café"],
                      content="One\nTwo — 🧠")
        status, anchor, saved, config = run(
            python, vault, packet("GET", "/api/status"),
            packet("POST", "/api/memories", first), packet("POST", "/api/memories", second),
            packet("GET", "/api/mcp-configs"),
        )
        assert Path(status["vault_path"]) == vault and status["counts"]["total"] == 0
        assert status["desktop"] and not status["history_enabled"]
        assert Path(config["configs"]["Codex"]["mcpServers"]["aion-memory"]["command"]) == python
        graph, note = run(
            python, vault, packet("GET", "/api/memories?include_nodes=1"),
            packet("GET", "/api/memories/note?" + urlencode({"path": saved["path"]})),
        )
        assert len(graph["nodes"]) == 2
        assert next(n for n in graph["nodes"] if n["path"] == saved["path"])["links"] == [anchor["path"]]
        assert second["content"] in note["content"]
        assert (vault / saved["path"]).is_file()
        answer, related, overview, preview = run(
            python, vault,
            packet("POST", "/api/knowledge/ask", {"query": "fixture"}),
            packet("POST", "/api/knowledge/related", {"path": anchor["path"]}),
            packet("POST", "/api/knowledge/insights", {"assistant": "Codex"}),
            packet("POST", "/api/desktop/import/preview", {
                "name": "review.md", "content": base64.b64encode(b"Preview only").decode(),
            }),
        )
        assert answer["sources"][0]["path"] == anchor["path"]
        assert related["backlinks"] == [saved["path"]]
        assert overview["total"] == 2
        assert preview["entries"][0]["text"] == "Preview only"
        print(f"Desktop discovery ({answer['mode']}), backlinks, counts and preview passed.")
        asyncio.run(verify_capture(python, vault, anchor["path"]))
        settings = "/api/desktop/history/settings"
        run(python, vault, packet("POST", settings, {"enabled": True}))
        restarted, edited, listing, disabled = run(
            python, vault, packet("GET", "/api/status"),
            packet("POST", "/api/memories", dict(first, content="Revised fixture")),
            packet("POST", "/api/desktop/history", {"action": "list", "path": anchor["path"]}),
            packet("POST", settings, {"enabled": False}),
        )
        assert restarted["history_enabled"] and edited["path"] == anchor["path"]
        assert len(listing["versions"]) == 1 and not disabled["enabled"]
        print("Desktop history opt-in, restart, version listing and disable passed.")
    print("Installed runtime passed create, link, exit, restart, read and MCP path checks.")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else DEFAULT)
