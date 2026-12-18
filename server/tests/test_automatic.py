"""Smart capture is exercised only against disposable shared folders."""

import asyncio
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from mcp import Client, StdioServerParameters

from aion_memory.automatic import SETTING, Candidate, capture, enabled, set_enabled
from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault, _split

PREFERENCE = Candidate(
    title="Release notes",
    fact="Use short bullet lists in release notes.",
    category="preference",
    project="Atlas",
)


@pytest.fixture
def shared(tmp_path: Path) -> SharedVault:
    (tmp_path / "Memory Index.md").write_text("# Test index", encoding="utf-8")
    (tmp_path / "Memories").mkdir()
    (tmp_path / "Sessions").mkdir()
    return SharedVault(tmp_path, "Codex")


def test_opt_in_pause_and_manual_save(shared: SharedVault) -> None:
    other = SharedVault(shared.root, "Claude")
    assert not enabled(shared)
    assert capture(shared, PREFERENCE).status == "paused"
    set_enabled(other, True)
    assert enabled(shared)
    set_enabled(other, False)
    assert capture(shared, PREFERENCE).status == "paused"
    assert not shared.list_recent_memories()
    shared.save_memory("Requested", "Keep this", "core", "low", [], [])
    assert len(shared.list_recent_memories()) == 1
    (shared.root / SETTING).write_bytes(b"garbage")
    assert not enabled(shared)


@pytest.mark.parametrize(
    "text",
    [
        "Hi there, how are you",
        "Thanks for helping me!",
        "OK",
        "Can we try this feature?",
        "Maybe use a different font next year.",
        "Never save this project detail.",
        "User: hi\nAssistant: nice to meet you",
        "Assistant: please keep every message",
        "Here is a password for the demo",
        "Keep this private key for next time.",
        "Contact example@example.test for testing",
        "Send 123-45-6789 to the printer.",
        "The client secret was replaced.",
        "My API_KEY is not for sharing",
        "A short token sk-example12345678 for testing.",
        "The user prefers [[../outside]]",
        "We should keep this private for now.",
        "The user asked for a quick status check.",
        "Call my phone number after lunch.",
        "This is the home address for delivery.",
        "Open [the file](../outside.md) for details.",
        "Keep this confidential draft around.",
        "Remember https://example.test/path for the demo",
    ],
)
def test_no_chatter_or_private_writes(shared: SharedVault, text: str) -> None:
    set_enabled(shared, True)
    result = capture(shared, PREFERENCE.model_copy(update={"fact": text}))
    assert result.status == "skipped" and text not in result.model_dump_json()
    assert not shared.list_recent_memories()
    assert (shared.root / SETTING).read_bytes() == b"on\n"


def test_metadata_and_link_checks(shared: SharedVault) -> None:
    set_enabled(shared, True)
    for bad in (
        {"title": "../wrong"},
        {"title": "API key"},
        {"project": "secret"},
        {"links": ["../elsewhere.md"]},
        {"links": ["Memories/Missing.md"]},
        {"links": ["Memory Index.md"]},
        {"next_step": "Private client material"},
        {"category": "milestone"},
    ):
        assert capture(shared, PREFERENCE.model_copy(update=bad)).status == "skipped"
    assert not shared.list_recent_memories()


def test_one_write_for_concurrent_assistants(shared: SharedVault) -> None:
    set_enabled(shared, True)
    assistants = [SharedVault(shared.root, a) for a in ("Claude", "Codex", "Antigravity")]
    with ThreadPoolExecutor(max_workers=3) as pool:
        results = list(pool.map(lambda v: capture(v, PREFERENCE), assistants))
    assert sorted(r.status for r in results) == ["created", "duplicate", "duplicate"]
    assert len({r.path for r in results}) == len(shared.list_recent_memories()) == 1
    path = results[0].path
    assert path
    before = (shared.root / path).stat().st_mtime_ns
    variant = Candidate(
        title="Changelog format",
        category="preference",
        project="atlas",
        fact="USE   short bullet lists in release notes!",
    )
    assert capture(shared, variant).status == "duplicate"
    assert (shared.root / path).stat().st_mtime_ns == before


def test_correct_preserves_details_and_stale_update_cannot_win(shared: SharedVault) -> None:
    set_enabled(shared, True)
    project = shared.save_memory(
        "Atlas", "Current project", "entity", "medium", ["project"], [], "Atlas"
    )
    first = capture(shared, PREFERENCE)
    assert first.path and first.status == "created"
    old = shared.read_memory(first.path)
    assert f"[[{project.title}]]" in old.content
    source = shared.root / first.path
    source.write_text(old.markdown + "\n## Extra\n\nKeep my own text.\n", encoding="utf-8")
    changed = PREFERENCE.model_copy(update={"fact": "Use a single paragraph in release notes."})
    assert capture(shared, changed).status == "review"
    correction = changed.model_copy(update={"previous_fact": PREFERENCE.fact})
    second = capture(SharedVault(shared.root, "Claude"), correction)
    assert second.status == "updated" and second.path == first.path
    assert (
        capture(
            shared,
            PREFERENCE.model_copy(
                update={"previous_fact": PREFERENCE.fact, "fact": "Stale edit should be ignored."}
            ),
        ).status
        == "review"
    )
    current = shared.read_memory(first.path)
    header, _ = _split(current.markdown)
    assert current.metadata.id == old.metadata.id
    assert current.metadata.created == old.metadata.created
    assert header["assistant"] == "Codex" and header["updated_by"] == "Claude"
    assert current.content.count(f"[[{project.title}]]") == 1
    assert changed.fact in current.content and "Keep my own text." in current.content
    assert PREFERENCE.fact not in current.content


def test_manual_note_and_other_projects_are_protected(shared: SharedVault) -> None:
    set_enabled(shared, True)
    note = shared.save_memory(
        PREFERENCE.title, "Preserve the old note.", "core", "medium", [], [], "Atlas"
    )
    before = shared.read_memory(note.path)
    for item in (
        PREFERENCE,
        PREFERENCE.model_copy(update={"project": "Other"}),
        PREFERENCE.model_copy(update={"previous_fact": "Preserve the old note."}),
    ):
        assert capture(shared, item).status == "review"
    assert shared.read_memory(note.path) == before
    assert len(shared.list_recent_memories()) == 1


def test_rephrased_or_racing_creations_require_review(shared: SharedVault) -> None:
    set_enabled(shared, True)
    created = capture(shared, PREFERENCE)
    reworded = Candidate(
        title="Changelog style",
        category="preference",
        project="Atlas",
        fact="The user prefers short bullet lists for release notes.",
    )
    review = capture(shared, reworded)
    assert review.status == "review" and review.path == created.path
    assert created.path
    old = shared.read_memory(created.path)
    with pytest.raises(MemoryFormatError, match="target changed"):
        shared.save_memory(old.title, "A different fact", "core", "low", [], [], expected="")
    assert shared.read_memory(created.path).markdown == old.markdown


def test_links_and_milestones(shared: SharedVault) -> None:
    set_enabled(shared, True)
    project = capture(
        shared,
        Candidate(
            category="project",
            title="Atlas",
            project="Atlas",
            fact="Atlas tracks launch deadlines across teams.",
        ),
    )
    assert project.path and project.path.startswith("Memories/")
    assert shared.read_memory(project.path).metadata.type == "entity"
    lesson = capture(
        shared,
        Candidate(
            category="lesson",
            project="Atlas",
            title="Timezone fix",
            fact="Using UTC timestamps prevents misplaced deadlines.",
        ),
    )
    assert lesson.path
    event = Candidate(
        title="Calendar release",
        category="milestone",
        project="Atlas",
        fact="The calendar shipped with timezone support.",
        decision="Use UTC.",
        next_step="Check daylight saving dates.",
        links=[lesson.path, project.path],
    )
    result = capture(shared, event)
    assert result.path and result.path.startswith("Sessions/")
    content = shared.read_memory(result.path).content
    assert f"[[{lesson.title}]]" in content and content.count(f"[[{project.title}]]") == 1
    assert "**Next step**" in content and "**Open questions**" in content
    assert capture(SharedVault(shared.root, "Antigravity"), event).status == "duplicate"
    assert len(shared.list_recent_memories()) == 3


def test_hardlinked_setting_does_not_enable_writes(shared: SharedVault) -> None:
    source = shared.root / "unrelated"
    source.write_bytes(b"on\n")
    os.link(source, shared.root / SETTING)
    assert not enabled(shared)
    with pytest.raises(MemoryFormatError):
        set_enabled(shared, False)
    assert source.read_bytes() == b"on\n"


async def exercise_stdio(shared: SharedVault) -> None:
    params = StdioServerParameters(
        command=sys.executable,
        args=["-I", "-B", "-m", "aion_memory"],
        env={"OBSIDIAN_VAULT_PATH": str(shared.root), "AION_ASSISTANT": "Antigravity"},
    )
    async with Client(params, read_timeout_seconds=30) as client:
        tools = {tool.name for tool in (await client.list_tools()).tools}
        assert "capture_memory" in tools and "save_memory" in tools
        for item, status in [
            (PREFERENCE, "paused"),
            (PREFERENCE, "created"),
            (PREFERENCE, "duplicate"),
            (PREFERENCE.model_copy(update={"fact": "Thanks!"}), "skipped"),
        ]:
            result = await client.call_tool("capture_memory", {"memory": item.model_dump()})
            assert not result.is_error and result.structured_content is not None
            assert result.structured_content["status"] == status
            if status == "paused":
                set_enabled(shared, True)
        assert "Antigravity" in shared.list_recent_memories()[0].title


def test_smart_stdio(shared: SharedVault) -> None:
    asyncio.run(exercise_stdio(shared))


async def desktop_sessions(shared: SharedVault) -> None:
    set_enabled(shared, True)
    arguments = {"memory": PREFERENCE.model_dump()}
    for assistant in ("Codex", "Gemini", "ChatGPT"):
        params = StdioServerParameters(
            command=sys.executable,
            args=["-I", "-B", "-m", "aion_memory"],
            env={"OBSIDIAN_VAULT_PATH": str(shared.root), "AION_ASSISTANT": assistant},
        )
        async with Client(params, read_timeout_seconds=30) as client:
            if assistant == "Codex":
                chat = await client.call_tool("capture_memory", {**arguments, "client": "ChatGPT"})
                assert chat.structured_content and chat.structured_content["status"] == "created"
                assert " - ChatGPT - " in chat.structured_content["path"]
                # Work mode attribution should never leak into an ordinary Codex call.
                event = {
                    "title": "Formatting",
                    "fact": "Format YAML using two spaces.",
                    "category": "decision",
                }
                code = await client.call_tool("capture_memory", {"memory": event})
                assert code.structured_content and " - Codex - " in code.structured_content["path"]
            if assistant == "Gemini":
                spoof = await client.call_tool("capture_memory", {**arguments, "client": "ChatGPT"})
                assert spoof.is_error
                event = {
                    "title": "Testing",
                    "fact": "Check calendar boundaries in UTC.",
                    "category": "lesson",
                }
                gemini = await client.call_tool("capture_memory", {"memory": event})
                assert (
                    gemini.structured_content
                    and " - Gemini - " in gemini.structured_content["path"]
                )
            repeat = await client.call_tool("capture_memory", arguments)
            assert repeat.structured_content and repeat.structured_content["status"] == "duplicate"
    assert len(shared.list_recent_memories()) == 3


def test_desktop_source_and_deduplication(shared: SharedVault) -> None:
    asyncio.run(desktop_sessions(shared))
