"""Regression coverage for live search, organizer labels and published project Markdown."""

import os
from pathlib import Path
from typing import Any

import pytest
from test_web import request_json

from aion_memory import embeddings, knowledge, organize, project_files
from aion_memory.shared import SharedVault
from aion_memory.store import Vault
from aion_memory.web import create_app


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> SharedVault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    root = tmp_path / "AI Memory"
    (root / "Memories").mkdir(parents=True)
    (root / "Sessions").mkdir()
    (root / "Memory Index.md").write_text("# Memory Index\n", encoding="utf-8")
    return SharedVault(root, "Codex")


@pytest.mark.parametrize("offset", [380, 385, 386, 396, 399, 400, 401, 410, 795])
def test_boundary(vault: SharedVault, offset: int) -> None:
    word = "tangerinequartz"
    line = ("padding " * 110)[: offset - 1] + " " + word + " confirmed today."
    note = vault.save_memory("Colors", "Intro\n\n" + line, "core", "medium", [], [])
    for mode in ("keyword", "hybrid"):
        result = knowledge.ask(vault, knowledge.Question(query=word, mode=mode))
        [source] = result["sources"]
        assert word in source["excerpt"] and len(source["excerpt"]) <= 400
        assert source["path"] == note.path
        assert (
            source["excerpt"]
            in vault.read_memory(note.path).markdown.splitlines()[source["line"] - 1]
        )


def test_long_unbroken_text_and_overlap() -> None:
    word = "a" * 400
    assert word in list(knowledge._chunks("Prefix " + word + " ending"))
    assert "".join(knowledge._chunks("x" * 1234)) == "x" * 1234
    phrase = "include these several words together"
    line = ("label " * 65) + phrase + " end"
    assert any(phrase in chunk for chunk in knowledge._chunks(line))


@pytest.mark.parametrize("unrelated_score", [0.30, 0.38])
def test_context_uses_more_than_a_single_literal(
    vault: SharedVault, monkeypatch: pytest.MonkeyPatch, unrelated_score: float
) -> None:
    wanted = vault.save_memory("Shelf", "Borrowed novels due at library.", "core", "high", [], [])
    other = vault.save_memory("Trip", "Book seats.", "core", "high", [], [])

    def similarities(q: str, docs: list[str]) -> list[float]:
        if q == "book return":
            return [0.27 if "novels" in d else unrelated_score for d in docs]
        return [0.45 if q == "book" and d in {"library", "novels"} else 0.05 for d in docs]

    monkeypatch.setattr(embeddings, "similarities", similarities)
    request = knowledge.Question(query="book return")
    assert [s["path"] for s in knowledge.ask(vault, request)["sources"]] == [wanted.path]
    (vault.root / wanted.path).unlink()
    assert knowledge.ask(vault, request)["status"] == "no_evidence"
    assert (
        knowledge.ask(vault, knowledge.Question(query="book seats"))["sources"][0]["path"]
        == other.path
    )


def test_single_word_variant(vault: SharedVault, monkeypatch: pytest.MonkeyPatch) -> None:
    note = vault.save_memory("Storage", "The database was migrated.", "core", "medium", [], [])
    vault.save_memory("Other", "The visitor travelled.", "core", "medium", [], [])
    monkeypatch.setattr(
        embeddings,
        "similarities",
        lambda q, docs: [0.8 if d == "migrated" else 0.29 for d in docs],
    )
    result = knowledge.ask(vault, knowledge.Question(query="migration"))
    assert [source["path"] for source in result["sources"]] == [note.path]


def test_catalog_external_edit_and_replacement(
    vault: SharedVault, monkeypatch: pytest.MonkeyPatch
) -> None:
    note = vault.save_memory("Text", "Forest", "core", "high", [], [])
    path = vault.root / note.path
    original = path.stat()
    question = knowledge.Question(query="forest")
    assert knowledge.ask(vault, question)["sources"]
    with monkeypatch.context() as patch:
        patch.setattr(vault, "read_memory", lambda *_: pytest.fail("unchanged note reparsed"))
        assert knowledge.ask(vault, question)["sources"]
    raw = path.read_text(encoding="utf-8")
    path.write_text(raw.replace("Forest", "Meadow"), encoding="utf-8", newline="\n")
    os.utime(path, ns=(original.st_atime_ns, original.st_mtime_ns))
    assert original.st_size == path.stat().st_size
    assert not knowledge.ask(vault, question)["sources"]
    assert vault.search_memories("meadow")
    outside = vault.root.parent / "link.md"
    outside.hardlink_to(path)
    assert not vault.search_memories("meadow")
    outside.unlink()
    path.rename(path.with_name("New name.md"))
    assert vault.search_memories("meadow")[0].path == "Memories/New name.md"
    path.with_name("New name.md").unlink()
    assert not vault.search_memories("meadow") and not vault._discovery


def test_same_labels_for_ask_search_and_insights(vault: SharedVault) -> None:
    note = vault.save_memory("Work", "Replace the tires.", "core", "high", ["car"], [], "Drive")
    before = vault.read_memory(note.path).markdown
    rules = [
        {"field": "tag", "match": "car", "tags": ["repairs"], "automatic": True},
        {"field": "project", "match": "drive", "tags": ["fleet"]},
        {"field": "tag", "match": "fleet", "tags": ["cascade"], "automatic": True},
    ]
    first = organize.handle(vault, "view", {})
    view = organize.handle(
        vault, "settings", {"settings": {"rules": rules}, "expected": first["expected"]}
    )
    suggestion = next(s for s in view["suggestions"] if "fleet" in s["tags"])

    def decide(data: dict[str, Any], action: str) -> dict[str, Any]:
        return organize.handle(
            vault,
            "decision",
            {
                "id": suggestion["id"],
                "expected": data["expected"],
                "outcome": action,
            },
        )

    def verify(tag: str, active: bool) -> None:
        assert bool(vault.search_memories("tires", tag=tag)) is active
        assert (
            bool(knowledge.ask(vault, knowledge.Question(query="tires", tag=tag))["sources"])
            is active
        )
        assert knowledge.insights(vault, knowledge.Scope(tag=tag))["total"] == int(active)

    verify("fleet", False)
    verify("repairs", True)
    accepted = decide(view, "accept")
    verify("fleet", True)
    verify("cascade", False)
    assert vault.search_memories("fleet")[0].path == note.path
    assert knowledge.insights(vault, knowledge.Scope())["tags"]["fleet"] == 1
    assert vault.read_memory(note.path).markdown == before
    app = create_app(shared_path=vault.root)
    status, result = request_json(app, "GET", "/api/memories", query="tag=fleet")
    assert status == 200 and [r["path"] for r in result["items"]] == [note.path]
    decide(accepted, "undo")
    verify("fleet", False)
    verify("repairs", True)


def test_files_follow_notes_and_external_edits(vault: SharedVault) -> None:
    folder = vault.root / project_files.FOLDER
    note = vault.save_memory("Agreement", "Use blue.", "core", "medium", ["decision"], [], "Atlas")
    [page] = folder.glob("*.md")
    assert "## Decisions" in page.read_text(encoding="utf-8")
    session = vault.save_memory(
        "Visit",
        "**Outcome** Café selected.\n\n**Next step** Book seats.",
        "episodic",
        "high",
        [],
        [],
        "ATLAS",
    )
    assert list(folder.glob("*.md")) == [page]
    path = vault.root / session.path
    source = path.read_text(encoding="utf-8")
    number = source.splitlines().index("**Outcome** Café selected.") + 1
    content = page.read_text(encoding="utf-8")
    assert "## Latest handoff" in content
    assert f"Café selected. — [[{session.path[:-3]}|Visit]] · line {number}" in content
    assert len(list(vault._scan())) == 2 and len(vault.search_memories("Café")) == 1
    previous_time = page.stat().st_mtime_ns
    organize.handle(vault, "view", {})
    assert page.stat().st_mtime_ns == previous_time
    path.write_text(source.replace("Café", "Hotel"), encoding="utf-8")
    app = create_app(shared_path=vault.root, desktop=True)
    assert request_json(app, "GET", "/api/memories", query="include_nodes=1")[0] == 200
    assert "Hotel selected." in page.read_text(encoding="utf-8")
    path.unlink()
    organize.handle(vault, "view", {})
    assert "Hotel" not in page.read_text(encoding="utf-8")
    vault.save_memory(note.title, "Use green.", "core", "medium", [], [], "Renamed")
    [new] = folder.glob("*.md")
    assert new != page and "Use green." in new.read_text(encoding="utf-8")
    (vault.root / note.path).unlink()
    project_files.refresh(vault)
    assert not new.exists()


def test_project_files_preserve_user_edits_and_isolate_paths(vault: SharedVault) -> None:
    project = "../../Mixed\\<bad>: name"
    note = vault.save_memory("Agreement", "First", "core", "medium", [], [], project)
    folder = vault.root / project_files.FOLDER
    [target] = folder.glob("*.md")
    manual = target.read_bytes() + b"\nMy edit\n"
    target.write_bytes(manual)
    other = folder / "Personal.md"
    other.write_bytes(b"keep")
    vault.save_memory(note.title, "Second", "core", "medium", [], [], project)
    assert target.read_bytes() == manual
    (vault.root / note.path).unlink()
    project_files.refresh(vault)
    assert target.read_bytes() == manual and other.read_bytes() == b"keep"


def test_project_files_standalone_and_unsafe_destination(tmp_path: Path) -> None:
    vault = Vault(tmp_path)
    note = vault.save_memory("Example", "First", "core", "medium", ["project/demo"], [])
    [target] = (tmp_path / project_files.FOLDER).glob("*.md")
    outside = tmp_path / "outside.md"
    outside.hardlink_to(target)
    vault.save_memory("Example", "Second", "core", "medium", ["project/demo"], [])
    assert "First" in outside.read_text(encoding="utf-8")
    assert vault.read_memory(note.path).content == "Second"
