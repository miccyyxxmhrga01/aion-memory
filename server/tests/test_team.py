import asyncio
import json
from pathlib import Path
from unittest.mock import AsyncMock, patch

import pytest

from aion_memory import team
from aion_memory import team_repo as git
from aion_memory import team_store as queue
from aion_memory.bridge import AgentReply


@pytest.fixture
def root(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    monkeypatch.setenv("AION_WORKSPACE", str(tmp_path))
    monkeypatch.setattr(queue, "runner_online", lambda: True)
    return tmp_path


def create(root: Path, **kwargs: int) -> queue.Job:
    return queue.start(
        queue.Request.model_validate(dict(project="sample", objective="Add two numbers", **kwargs)),
        root / "memory",
    )


def respond(**data: object) -> AgentReply:
    return AgentReply(status="SUCCESS", conversation_id="example", response=json.dumps(data))


def responses(repair: bool = False) -> list[AgentReply]:
    plan = respond(contract="add", codex_files=["src/add.js"], antigravity_files=["add.test.js"])

    def build(value: str) -> AgentReply:
        return respond(
            summary="add",
            files=[{"name": "src/add.js", "content": f"module.exports=(a,b)=>{value};"}],
        )

    test = respond(
        summary="test",
        files=[{"name": "add.test.js", "content": "assert(require('./src/add')(2,4)===6, 'sum')"}],
    )
    ok = respond(approved=True, summary="correct")
    result = [plan]
    if repair:
        result.extend([build("a-b"), test, respond(approved=False, summary="add instead"), ok])
    return [*result, build("a+b"), test, ok, ok]


@pytest.mark.parametrize("repair", [True, False])
def test_full_project(root: Path, repair: bool) -> None:
    job = create(root)
    with patch.object(team, "invoke", side_effect=responses(repair)) as invoke:
        team.run(job.id)
    done = queue.read(job.id)
    assert done.state == "completed", done.message
    assert done.repairs == int(repair)
    assert done.calls == invoke.call_count == (9 if repair else 5)
    assert any("passed 1" in c for c in done.checks)
    assert git.git(root / "sample", "rev-parse", "HEAD") == done.revision
    assert git.git(root / "sample", "status", "--porcelain") == ""
    assert (root / "sample/src/add.js").exists()
    assert done.tasks[1].agent != done.tasks[3].agent
    if repair:
        assert "add instead" in invoke.call_args_list[5].args[1]


def test_controls(root: Path) -> None:
    job = create(root)
    with pytest.raises(ValueError):
        create(root)
    assert queue.control(job.id, "pause")["state"] == "paused"
    assert queue.control(job.id, "resume")["state"] == "queued"
    assert queue.control(job.id, "stop")["state"] == "stopped"
    with patch.object(team, "invoke") as agent:
        team.run(job.id)
        agent.assert_not_called()
    with pytest.raises(ValueError):
        queue.control(job.id, "resume")


def test_stop_in_flight(root: Path) -> None:
    job = create(root)

    async def stop() -> None:
        async def hang(*args: object, **kwargs: object) -> None:
            queue.atomic(queue.folder(job.id) / "command", "stop")
            await asyncio.sleep(30)

        with patch.object(team, "invoke", new=AsyncMock(side_effect=hang)):
            await asyncio.wait_for(team.execute(job), timeout=6)

    asyncio.run(stop())
    assert queue.read(job.id).state == "stopped"
    assert not (root / "sample").exists()


@pytest.mark.parametrize(
    "limits", [{"budget_cents": 3, "reserve_cents": 1}, {"max_calls": 5}, {"max_repairs": 0}]
)
def test_limits(root: Path, limits: dict[str, int]) -> None:
    job = create(root, **limits)
    with patch.object(team, "invoke", side_effect=responses(True)):
        team.run(job.id)
    failed = queue.read(job.id)
    assert failed.state == "failed" and "limit" in failed.message
    assert failed.calls <= limits.get("budget_cents", 5)
    assert not (root / "sample").exists()


@pytest.mark.parametrize(
    "name",
    [
        "../a.txt",
        "a/.env",
        "a/.git/hooks.js",
        "C:/x.js",
        "a\\b.ts",
        "CON.txt",
        "f.py:stream",
        "dir./file.js",
    ],
)
def test_unsafe_name(name: str) -> None:
    with pytest.raises(ValueError):
        queue.file_name(name)


def test_overlap_and_unassigned(root: Path) -> None:
    with pytest.raises(ValueError):
        team.validate_plan(
            team.Plan(contract="x", codex_files=["a.py"], antigravity_files=["A.py"])
        )
    job = create(root)
    with pytest.raises(ValueError):
        git.commit(job, job.tasks[0], {"extra.txt": "bad"})


def test_destination_collision(root: Path) -> None:
    job = create(root)
    (root / "sample").mkdir()
    (root / "sample/existing.txt").write_text("keep")
    with patch.object(team, "invoke", side_effect=responses()):
        team.run(job.id)
    assert queue.read(job.id).state == "failed"
    assert (root / "sample/existing.txt").read_text() == "keep"


def test_no_host_modules() -> None:
    with pytest.raises(Exception, match="Missing module"):
        git.checks({"a.test.js": "require('fs')"})
    with pytest.raises(ValueError, match="no assertions"):
        git.checks({"a.test.js": "true"})
