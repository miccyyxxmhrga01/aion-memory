from datetime import date
from pathlib import Path

import pytest
import yaml

from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault


@pytest.fixture
def shared(tmp_path: Path) -> Path:
    root = tmp_path / "AI Memory"
    (root / "Sessions").mkdir(parents=True)
    (root / "Memories").mkdir()
    (root / "Memory Index.md").write_text("# Shared memory", encoding="utf-8")
    return root


def test_three_writers(shared: Path) -> None:
    claude, codex, ag = [SharedVault(shared, a) for a in ("Claude", "Codex", "Antigravity")]
    record = claude.save_memory("Layout", "Two panes", "core", "high", ["ui"], [], "Demo")
    assert record.path.startswith(f"Memories/{date.today()} ")
    assert record.path.endswith(" - Claude - Layout.md")
    assert codex.search_memories("two", "core", "ui")[0].path == record.path
    change = codex.save_memory("Layout", "One pane", "core", "high", ["ui"], ["Memory Index"])
    assert record.path == change.path
    assert record.metadata.id == change.metadata.id
    raw = ag.read_memory(record.path).markdown
    header = yaml.safe_load(raw.split("---\n")[1])
    assert header["project"] == "Demo" and header["assistant"] == "Claude"
    assert header["updated_by"] == "Codex"
    assert "[[Memory Index]]" in raw
    other = ag.save_memory("Atlas", "Draft", "entity", "low", ["active"], [change.path])
    assert other.path.endswith(" - Antigravity - Atlas.md")
    assert "[[" + record.title + "]]" in claude.read_memory(other.path).content
    last = codex.save_memory("Decision", "Approved", "episodic", "medium", [], ["Atlas"])
    assert last.path == f"Sessions/{date.today()} - Codex - Decision.md"
    assert ag.read_memory(last.path).content.count(other.title) == 1
    assert len(claude.list_recent_memories()) == 3
    assert len(ag.search_memories("", type="entity")) == 1


def test_legacy(shared: Path) -> None:
    name = "Sessions/2026-01-01 - Claude - First.md"
    text = "---\ndate: 2026-01-01\nassistant: Claude\nproject: Demo\n---\n# First\n\nPrior"
    (shared / name).write_text(text, encoding="utf-8")
    bridge = SharedVault(shared, "Codex")
    assert bridge.read_memory("Memory Index.md").content == "# Shared memory"
    hit = bridge.search_memories("prior")[0]
    assert hit.metadata.type == "episodic"
    assert bridge.read_memory(name).markdown == text
    saved = bridge.save_memory(hit.title, "New", "episodic", "low", [], [])
    assert saved.path == name
    assert saved.metadata.created == date(2026, 1, 1)
    assert "project: Demo" in bridge.read_memory(name).markdown


def test_scope(shared: Path) -> None:
    bridge = SharedVault(shared, "Codex")
    (shared / "Other.md").write_text("untouched", encoding="utf-8")
    for path in [
        "../outside.md",
        "Other.md",
        "Sessions/../Other.md",
        "Memories/C:bad.md",
        "Memories/..\\private.md",
        "00_System/Dashboard.md",
        "Memories/NUL.md",
    ]:
        with pytest.raises(MemoryFormatError):
            bridge.read_memory(path)
    with pytest.raises(MemoryFormatError):
        bridge.save_memory("bad", "body", "core", "low", [], ["../Other.md"])
    with pytest.raises(MemoryFormatError):
        bridge.save_memory("../Other", "body", "core", "low", [], [])
    assert not list((shared / "Memories").iterdir())
    assert (shared / "Other.md").read_text(encoding="utf-8") == "untouched"
    with pytest.raises(ValueError):
        SharedVault(shared, "unknown")
    with pytest.raises(FileNotFoundError):
        SharedVault(shared.parent, "Codex")


def test_keep_unknown_properties_and_long_title(shared: Path) -> None:
    v = SharedVault(shared, "Claude")
    name = "A" * 118
    a = v.save_memory(name, "A body", "core", "low", [], [])
    b = v.save_memory("B", "Another", "entity", "medium", [], [a.path])
    assert f"[[{a.title}]]" in v.read_memory(b.path).content
    assert v.save_memory(a.title, "A2", "core", "low", [], []).path == a.path
    with pytest.raises(MemoryFormatError):
        v.save_memory("B", "Avoid overwrite", "core", "low", [], [])


def test_chatgpt_and_gemini_assistants(shared: Path) -> None:
    chatgpt = SharedVault(shared, "ChatGPT")
    gemini = SharedVault(shared, "Gemini")
    saved = chatgpt.save_memory("Prompt style", "Keep concise", "core", "high", ["style"], [])
    assert saved.path.endswith(" - ChatGPT - Prompt style.md")
    updated = gemini.save_memory("Prompt style", "Keep concise and direct", "core", "high", ["style"], [])
    assert updated.path == saved.path
    assert updated.metadata.id == saved.metadata.id
    hits = chatgpt.search_memories("direct", "core", "style")
    assert [h.path for h in hits] == [saved.path]
    note = gemini.read_memory(saved.path)
    header = yaml.safe_load(note.markdown.split("---\n")[1])
    assert header["assistant"] == "ChatGPT" and header["updated_by"] == "Gemini"
    session = gemini.save_memory("Sync", "Reviewed prompt rules", "episodic", "medium", [], ["Prompt style"])
    assert session.path == f"Sessions/{date.today()} - Gemini - Sync.md"
    assert f"[[{saved.title}]]" in chatgpt.read_memory(session.path).content
