"""Run directly for a non-destructive test of the complete stdio connection."""

import asyncio
import shutil
import sys
import tempfile
from pathlib import Path

from mcp import Client, StdioServerParameters

STARTER = Path(__file__).resolve().parents[2] / "vault"


async def exercise(folder: Path) -> None:
    params = StdioServerParameters(
        command=sys.executable,
        args=["-m", "aion_memory"],
        env={"OBSIDIAN_VAULT_PATH": str(folder), "PYTHONDONTWRITEBYTECODE": "1"},
    )
    async with Client(params, read_timeout_seconds=30) as client:
        schemas = {tool.name: tool.input_schema for tool in (await client.list_tools()).tools}
        assert set(schemas) == {
            "save_memory",
            "search_memories",
            "read_memory",
            "list_recent_memories",
            "ask_aion",
            "related_memories",
            "memory_insights",
        }
        assert set(schemas["save_memory"]["required"]) == {
            "title",
            "content",
            "type",
            "importance",
            "tags",
            "links",
        }
        print("Connected to all seven standalone MCP tools.")
        args = {
            "title": "Smoke test review",
            "type": "core",
            "content": "For a crescent preview, attach a sample trail card.",
            "importance": "high",
            "tags": ["#review", "smoke-check"],
            "links": ["Night Atlas", "[[Night Atlas]]"],
        }
        save = await client.call_tool("save_memory", args)
        first = save.structured_content
        assert not save.is_error and first is not None
        path = first["path"]
        assert path == "01_Core_Memory/Smoke test review.md"
        read = await client.call_tool("read_memory", {"path": path})
        data = read.structured_content
        assert not read.is_error and data is not None
        assert data["markdown"] == (folder / path).read_text(encoding="utf-8")
        assert data["content"].count("[[Night Atlas]]") == 1
        print(f"Saved and read {path} with one wikilink.")
        result = await client.call_tool(
            "search_memories", {"query": "crescent", "type": "core", "tag": "smoke-check"}
        )
        assert not result.is_error and result.structured_content is not None
        hit = result.structured_content["result"][0]
        assert hit["path"] == path and "crescent" in hit["snippet"] and hit["score"] > 0
        answer = await client.call_tool(
            "ask_aion", {"question": {"query": "crescent", "tag": "smoke-check"}}
        )
        assert answer.structured_content and answer.structured_content["sources"][0]["path"] == path
        stats = await client.call_tool("memory_insights", {"filters": {"tag": "smoke-check"}})
        assert stats.structured_content and stats.structured_content["total"] == 1
        links = await client.call_tool("related_memories", {"path": path})
        assert links.structured_content and "suggestions" in links.structured_content

        args["content"] = "The crescent preview now uses two cards."
        updated = await client.call_tool("save_memory", args)
        assert not updated.is_error and updated.structured_content is not None
        assert first["metadata"]["id"] == updated.structured_content["metadata"]["id"]
        assert "two cards" in (folder / path).read_text(encoding="utf-8")
        recent = await client.call_tool("list_recent_memories", {"limit": 1})
        assert not recent.is_error and recent.structured_content is not None
        assert [m["path"] for m in recent.structured_content["result"]] == [path]
        print("Search, update identity and recency verified.")

        denied = await client.call_tool("read_memory", {"path": "../outside.md"})
        assert denied.is_error and "relative memory path" in str(denied.content)
        bad = await client.call_tool("save_memory", {**args, "importance": "urgent"})
        assert bad.is_error
        print("Rejected an unsafe path and an invalid importance value.")


def test_stdio() -> None:
    with tempfile.TemporaryDirectory(prefix="aion-") as tmp:
        folder = Path(tmp) / "Test vault"
        folder.mkdir()
        # Copy only the three fictional fixtures, never a user's full vault.
        for relative in (
            "01_Core_Memory/Review preferences.md",
            "02_Episodic_Logs/2026-12-16 Pilot site decision.md",
            "03_Entities/Night Atlas.md",
        ):
            src = STARTER / relative
            if src.is_file() and not src.is_symlink():
                (folder / relative).parent.mkdir(exist_ok=True)
                shutil.copyfile(src, folder / relative)
        asyncio.run(exercise(folder))
    print("Passed. The temporary vault was removed.")


if __name__ == "__main__":
    test_stdio()
