import asyncio
import json
import os
from pathlib import Path
from unittest.mock import AsyncMock, Mock, patch

import pytest

from aion_memory.__main__ import build_server
from aion_memory.bridge import Agent, AgentReply, dispatch, parse_edit
from aion_memory.shared import SharedVault
from aion_memory.workspace import LIMIT, Target


@pytest.fixture
def root(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.setenv("AION_WORKSPACE", str(tmp_path))
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    monkeypatch.setenv("AION_CODEX_EXE", str(tmp_path / "codex.exe"))
    monkeypatch.setenv("OBSIDIAN_VAULT_PATH", "private")
    return tmp_path


@pytest.mark.parametrize("task", [" ", "a\x00b", "x" * 8001])
def test_invalid_task(task: str) -> None:
    with pytest.raises(ValueError, match="Provide a task"):
        asyncio.run(dispatch(task))


@pytest.mark.parametrize("agent", ["Codex", "Antigravity"])
def test_dispatch(root: Path, agent: Agent) -> None:
    if agent == "Antigravity":
        output = b'{"event":"result","result":{"conversation_id":"abc","status":"SUCCESS","response":"42"}}'
    else:
        output = (
            b'{"type":"thread.started","thread_id":"abc"}\n'
            b'{"type":"item.completed","item":{"type":"agent_message","text":"42"}}\n'
            b'{"type":"turn.completed"}'
        )
    child = Mock(returncode=0, communicate=AsyncMock(return_value=(output, None)))
    with patch("asyncio.create_subprocess_exec", return_value=child) as launch:
        reply = asyncio.run(dispatch("6 * 7", agent))
        assert reply.response == "42" and reply.conversation_id == "abc"
        args, kwargs = launch.call_args
        assert b"6 * 7" in child.communicate.call_args.args[0]
        assert "6 * 7" not in str(args)
        if agent == "Codex":
            assert "read-only" in args and "--ignore-user-config" in args
        else:
            assert "mcp(*)" in args[args.index("--settings") + 1]
        assert "OBSIDIAN_VAULT_PATH" not in kwargs["env"]
        assert "AION_WORKSPACE" not in kwargs["env"]
        assert not Path(kwargs["cwd"]).exists()
        child.communicate.return_value = (b'{"status":"ERROR"}', None)
        with pytest.raises(ValueError, match="successful JSON"):
            asyncio.run(dispatch("test", agent))
        child.returncode = 1
        with pytest.raises(ValueError, match="exited"):
            asyncio.run(dispatch("test", agent))


def test_failure_detail_surfaces_clean_errors(root: Path) -> None:
    codex_out = (
        b'{"type":"turn.failed","error":{"message":"You hit your usage limit. Try again later."}}'
    )
    child = Mock(returncode=1, communicate=AsyncMock(return_value=(codex_out, b"")))
    with patch("asyncio.create_subprocess_exec", return_value=child):
        with pytest.raises(ValueError, match="usage limit"):
            asyncio.run(dispatch("hi", "Codex"))

    agy_out = b'{"event":"error","message":"Authentication expired."}'
    child = Mock(returncode=1, communicate=AsyncMock(return_value=(agy_out, b"")))
    with patch("asyncio.create_subprocess_exec", return_value=child):
        with pytest.raises(ValueError, match="Authentication expired"):
            asyncio.run(dispatch("hi", "Antigravity"))

    stderr_noise = (
        b"WARNING: interactive approval disabled\n"
        b"- ignore this bullet\n"
        b"Network unreachable\n"
    )
    child = Mock(returncode=1, communicate=AsyncMock(return_value=(b"", stderr_noise)))
    with patch("asyncio.create_subprocess_exec", return_value=child):
        with pytest.raises(ValueError, match="Network unreachable"):
            asyncio.run(dispatch("hi", "Codex"))

    stderr_path = rb"Error reading C:\Users\secret\file.py"
    child = Mock(returncode=1, communicate=AsyncMock(return_value=(b"", stderr_path)))
    with patch("asyncio.create_subprocess_exec", return_value=child):
        with pytest.raises(ValueError, match="Check CLI login and quota"):
            asyncio.run(dispatch("hi", "Codex"))


@pytest.mark.parametrize(
    "name",
    [
        "",
        "../escape.py",
        "./test.py",
        "/test.py",
        "C:/file.txt",
        "a\\b.py",
        ".git/config.txt",
        ".env",
        "thing.exe",
        "NUL.txt",
        "bad:ads.txt",
        "dir./file.txt",
        "bad//path.txt",
        "memory/Projects.md",
    ],
)
def test_bad_path(root: Path, name: str) -> None:
    with pytest.raises(ValueError):
        Target(name, root / "memory")


def test_file_guard(root: Path) -> None:
    path = root / "target.py"
    vault = root / "memory"
    first, late = Target(path.name, vault), Target(path.name, vault)
    assert first.apply("old\r\n") == "created"
    with pytest.raises(ValueError, match="File changed"):
        late.apply("stale")
    current = Target(path.name, vault)
    assert current.apply("old\n") == "unchanged"
    assert current.apply("new\n") == "updated"
    with pytest.raises(ValueError, match="File changed"):
        current.apply("stale")
    assert path.read_bytes() == b"new\r\n"
    os.link(path, root / "alias.py")
    with pytest.raises(ValueError):
        Target(path.name, vault)


def test_reject_non_text(root: Path) -> None:
    for data in [b"\x00", b"a" * (LIMIT + 1), b"\xff"]:
        (root / "file.txt").write_bytes(data)
        with pytest.raises(ValueError):
            Target("file.txt", root / "memory")


def test_edit(root: Path) -> None:
    path = root / "file.txt"
    path.write_text("original", encoding="utf-8")
    target = Target("file.txt", root / "memory")
    with patch("aion_memory.bridge.invoke") as invoke:
        for invalid in [
            "{}",
            '{"summary":"oops","content":"x","path":"other.txt"}',
            '{"summary":"oops","content":""}',
        ]:
            invoke.return_value = AgentReply(
                conversation_id="id", status="SUCCESS", response=invalid
            )
            with pytest.raises(ValueError):
                asyncio.run(dispatch("edit", target=target))
            assert path.read_bytes() == b"original"
        invoke.return_value = AgentReply(
            conversation_id="id",
            status="SUCCESS",
            response=json.dumps({"summary": "updated", "content": "edited"}),
        )
        reply = asyncio.run(dispatch("edit", target=target))
        assert reply.action == "updated" and reply.file == path.name
        assert "original" in invoke.call_args.args[1]
        assert path.read_bytes() == b"edited"


def test_duplicate_structured_result() -> None:
    first = '{"content":"value","summary":"ok"}\n'
    second = '{"summary":"ok","content":"value"}'
    assert parse_edit(first + second).content == "value"
    with pytest.raises(ValueError, match="Conflicting"):
        parse_edit(first + second.replace("value", "different"))


def test_timeout_stops_worker(root: Path) -> None:
    child = Mock(returncode=None, communicate=AsyncMock(side_effect=TimeoutError), wait=AsyncMock())
    with patch("asyncio.create_subprocess_exec", return_value=child):
        with pytest.raises(ValueError, match="timed out"):
            asyncio.run(dispatch("test"))
        child.kill.assert_called_once()
        child.wait.assert_awaited_once()


@pytest.mark.parametrize("caller,worker", [("Antigravity", "Codex"), ("Codex", "Antigravity")])
def test_mcp_file_exchange(root: Path, caller: str, worker: str) -> None:
    memory = root / "memory"
    (memory / "Memories").mkdir(parents=True)
    (memory / "Sessions").mkdir()
    (memory / "Memory Index.md").write_text("# Memory", encoding="utf-8")
    server = build_server(SharedVault(memory, caller))
    tools = {tool.name for tool in asyncio.run(server.list_tools())}
    name = "ask_" + worker.lower()
    assert name in tools and "ask_" + caller.lower() not in tools
    with patch("aion_memory.bridge.invoke") as invoke:
        invoke.return_value = AgentReply(
            conversation_id="id",
            status="SUCCESS",
            response='{"summary":"created","content":"test"}',
        )
        asyncio.run(server.call_tool(name, {"task": "Create example", "file": "example.txt"}))
        assert invoke.call_args.args[0] == worker
        assert (root / "example.txt").read_bytes() == b"test"
