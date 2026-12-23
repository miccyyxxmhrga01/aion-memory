"""Exercise discovery and evidence on disposable, synthetic vaults only."""

import base64
import json
import os
from pathlib import Path
from typing import Any

import pytest

from aion_memory import (
    automatic,
    clusters,
    embeddings,
    evidence,
    explore,
    knowledge,
    organize,
    sources,
)
from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault
from aion_memory.store import Vault


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> SharedVault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    root = tmp_path / "vault"
    root.mkdir()
    (root / "Memory Index.md").write_text("# Test index", encoding="utf-8")
    (root / "Memories").mkdir()
    (root / "Sessions").mkdir()
    return SharedVault(root, "Codex")


def upload(vault: Vault, text: str, name: str = "manual.txt") -> Any:
    return sources.handle(
        vault, "file", {"name": name, "content": base64.b64encode(text.encode()).decode()}
    )


def dated(vault: Vault, text: str, when: int) -> Any:
    message = {"author": {"role": "user"}, "create_time": when, "content": {"parts": [text]}}
    return upload(
        vault,
        json.dumps([{"title": "Meeting", "mapping": {"t": {"message": message}}}]),
        str(when) + ".json",
    )


def ask(vault: Vault, query: str, **kw: Any) -> Any:
    return explore.dashboard(
        vault, "ask", {"query": query, "mode": "keyword", "include_archive": True, **kw}
    )


def test_first_mentions_and_exact_citations(vault: SharedVault) -> None:
    vault.save_memory("Atlas", "A discussion about Atlas.", "core", "medium", [], [])
    upload(vault, "Manual\nAtlas on paper.")
    dated(vault, "Atlas in November.", 1700000000)
    early = dated(vault, "Notes\nWe discussed Atlas.\nAtlas Atlas Atlas", 1600000000)
    result = ask(vault, "When did I first mention Atlas?")
    assert result["order"] == "first"
    rows = result["sources"]
    assert len(rows) == 4 and rows[-1]["date"] is None
    assert rows[0]["date"].startswith("2020-09-13")
    assert rows[0]["path"] == "source:" + early["id"] and rows[0]["line"] == 2
    turn = sources.handle(vault, "read", {"id": early["id"], "turn": rows[0]["turn"]})["turns"][0]
    assert turn["text"].splitlines()[1] == rows[0]["excerpt"]
    assert len(ask(vault, "Atlas", paths=[], source_since="2023-01-01")["sources"]) == 1
    sources.handle(vault, "exclude", {"id": early["id"]})
    assert ask(vault, "When was Atlas first mentioned?")["sources"][0]["date"].startswith("2023")
    assert (
        len(knowledge.ask(vault, knowledge.Question(query="Atlas", mode="keyword"))["sources"]) == 1
    )
    assert not ask(vault, "paper", include_archive=False)["sources"]


def test_semantic_file_search_and_batching(
    vault: SharedVault, monkeypatch: pytest.MonkeyPatch
) -> None:
    upload(vault, "Unrelated text\n" * 260 + "The automobile needs four new tires before winter.")

    def similarities(query: str, texts: list[str]) -> list[float]:
        return [0.66 if "automobile" in text else 0 for text in texts]

    monkeypatch.setattr(embeddings, "similarities", similarities)
    assert not ask(vault, "car wheels")["sources"]
    result = ask(vault, "car wheels", mode="hybrid")
    assert result["mode"] == "hybrid" and result["sources"][0]["line"] == 261
    assert result["sources"][0]["role"] == "document"


def test_extract_review_and_citations(vault: SharedVault) -> None:
    fact = "I prefer compact navigation in the Atlas dashboard."
    upload(vault, "Notes\n" + fact)
    sources.insert_live(
        vault,
        "id",
        "CLI",
        [
            {"role": "user", "text": fact},
            {"role": "assistant", "text": "I prefer huge screens and menus."},
        ],
    )
    proposals = evidence.review(vault, {})
    assert proposals["total"] == 1 and not proposals["enabled"]
    first = proposals["items"][0]
    assert first["text"] == fact and len(first["refs"]) == 2
    action = {"id": first["id"], "action": "accept"}
    with pytest.raises(MemoryFormatError, match="approve"):
        evidence.review(vault, action)
    with pytest.raises(MemoryFormatError, match="Smart Auto-Memory"):
        evidence.review(vault, {**action, "approved": True})
    assert not list((vault.root / "Memories").iterdir())
    evidence.review(vault, {**action, "action": "dismiss"})
    assert evidence.review(vault, {})["total"] == 0
    evidence.review(vault, {**action, "action": "undo"})
    automatic.set_enabled(vault, True)
    saved = evidence.review(
        vault, {**action, "title": "Navigation", "project": "Atlas", "approved": True}
    )
    note = vault.read_memory(saved["path"])
    assert fact in note.content and note.content.count("](#sources/") == 2
    assert "reviewed-import" in note.metadata.tags and "huge screens" not in note.content
    assert evidence.review(vault, {})["total"] == 0


def test_stale_proposal_and_guarded_undo(vault: SharedVault) -> None:
    old = "Atlas backend uses SQLite for project storage."
    new = "Atlas backend now uses Postgres for project storage."
    note = vault.save_memory(
        "Database", old + "\n\nKeep this paragraph.", "core", "medium", ["database"], []
    )
    path = vault.root / note.path
    os.utime(path, (1500000000, 1500000000))
    dated(vault, new, 1700000000)
    result = evidence.review(vault, {})["items"][0]
    assert result["kind"] == "update" and result["target"]["before"] == old
    change = {"id": result["id"], "action": "accept", "approved": True}
    original = path.read_bytes()
    path.write_bytes(original + b"\nAn external edit.\n")
    with pytest.raises(MemoryFormatError, match="Evidence changed"):
        evidence.review(vault, change)
    assert b"An external edit" in path.read_bytes()
    path.write_bytes(original)
    os.utime(path, (1500000000, 1500000000))
    evidence.review(vault, change)
    assert path.read_bytes().startswith(original.replace(old.encode(), new.encode()))
    undo = {"action": "undo", "id": result["id"]}
    evidence.review(vault, undo)
    assert path.read_bytes() == original
    assert evidence.review(vault, {})["items"][0]["id"] == result["id"]
    evidence.review(vault, change)
    path.write_bytes(path.read_bytes() + b"\nLater edit\n")
    with pytest.raises(MemoryFormatError, match="newer edit"):
        evidence.review(vault, undo)
    assert b"Later edit" in path.read_bytes()


def test_standalone_accept_and_clusters(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    monkeypatch.setattr(embeddings, "_model", lambda: None)
    (tmp_path / "standalone").mkdir()
    vault = Vault(tmp_path / "standalone")
    upload(vault, "I prefer large wooden desks in my office.")
    proposal = evidence.review(vault, {})["items"][0]
    saved = evidence.review(vault, {"id": proposal["id"], "action": "accept", "approved": True})
    assert "#sources/" in vault.read_memory(saved["path"]).content
    paths = {
        vault.save_memory(
            name, "Study the planets in the solar system.", "core", "medium", ["astronomy"], []
        ).path
        for name in ("Saturn", "Jupiter")
    }
    view = clusters.groups(vault)
    assert view["mode"] == "keyword" and len(view["groups"]) == 1
    assert set(view["groups"][0]["paths"]) == paths


def test_tag_evaluation_and_layout_restore(vault: SharedVault) -> None:
    a, b, c = [
        vault.save_memory(
            name, "Atlas data management for the field.", "core", "medium", [], [], project
        )
        for name, project in (("Alpha", "Team"), ("Beta", "Team/Lab"), ("Gamma", "River"))
    ]
    original = {n.path: (vault.root / n.path).read_bytes() for n in [a, b, c]}
    view = organize.handle(vault, "view", {})
    rules = [
        {"field": "contains", "match": "Atlas", "tags": ["evidence"]},
        {"field": "project", "match": "Team", "tags": ["planning"], "automatic": True},
    ]
    view = organize.handle(
        vault,
        "settings",
        {"expected": view["expected"], "settings": {"model": "rules", "rules": rules}},
    )

    def op(operation: str, **kwargs: Any) -> Any:
        nonlocal view
        view = organize.handle(
            vault, "tools", {"expected": view["expected"], "op": operation, **kwargs}
        )
        return view

    sample = op("sample")["runs"][0]
    assert sample["total"] == sample["covered"] == 3
    assert sample["judged"] == 0 and sample["suggested"] == ["evidence"]
    assert len(sample["ratings"]) == 4
    op("grade", id=sample["id"], rating=0, correct=True)
    graded = op("grade", id=sample["id"], rating=1, correct=False)["runs"][0]
    assert graded["judged"] == 2 and graded["correct"] == 1
    assert all("evidence" not in note["tags"] for note in view["notes"])
    assert op("sample")["runs"][1] == graded
    before = organize.labels(vault)
    snapshot = op("snapshot", name="Team filing")["trees"][0]
    with pytest.raises(MemoryFormatError, match="different folders"):
        op("merge", source="Projects/Team", destination="Projects/Team/Lab")
    op("merge", source="Projects/Team", destination="Projects/River")
    assert organize.labels(vault)[a.path]["folder"] == "Projects/River"
    assert organize.labels(vault)[b.path]["folder"] == "Projects/River/Lab"
    assert len(view["trees"][1]["changes"]) == 2
    extra = vault.save_memory("Another", "New text", "core", "low", [], [], "New")
    with pytest.raises(MemoryFormatError, match="changed"):
        op("restore", id=snapshot["id"])
    view = organize.handle(vault, "view", {})
    reverse = op("restore", id=snapshot["id"])["trees"][0]
    after = organize.labels(vault)
    assert after.pop(extra.path)["folder"] == "Projects/New"
    assert after == before
    op("restore", id=reverse["id"])
    assert organize.labels(vault)[a.path]["folder"] == "Projects/River"
    assert all((vault.root / k).read_bytes() == v for k, v in original.items())


def test_exclusion_invalidates_proposal_and_rejects_forged_accept(vault: SharedVault) -> None:
    from pydantic import ValidationError

    automatic.set_enabled(vault, True)
    source = upload(vault, "I prefer watercolor renderings for landscape sketches.")
    change = evidence.review(vault, {})["items"][0]
    request = {"id": change["id"], "action": "accept"}
    with pytest.raises(ValidationError):
        evidence.review(vault, {**request, "approved": "true"})
    sources.handle(vault, "exclude", {"id": source["id"]})
    with pytest.raises(MemoryFormatError, match="Evidence changed"):
        evidence.review(vault, {**request, "approved": True})
    assert not list((vault.root / "Memories").iterdir())


def test_folder_decision_undo_preserves_merge_and_tag_grading_stays_versioned(
    vault: SharedVault,
) -> None:
    note = vault.save_memory(
        "Alpha", "A stable template for monthly reporting.", "core", "medium", [], [], "Atlas"
    )
    vault.save_memory("Beta", "Independent design", "core", "medium", [], [], "Other")
    view = organize.handle(vault, "view", {})

    def call(action: str, **body: Any) -> Any:
        nonlocal view
        view = organize.handle(vault, action, {"expected": view["expected"], **body})
        return view

    call(
        "settings",
        settings={
            "model": "rules",
            "rules": [
                {"field": "project", "match": "Atlas", "tags": ["reporting"], "folder": "Archive"}
            ],
        },
    )
    run = call("tools", op="sample")["runs"][0]
    call("tools", op="merge", source="Projects/Atlas", destination="Projects/Other")
    ident = view["suggestions"][0]["id"]
    call("decision", id=ident, outcome="accept")
    assert organize.labels(vault)[note.path]["folder"] == "Archive"
    call("decision", id=ident, outcome="undo")
    assert organize.labels(vault)[note.path]["folder"] == "Projects/Other"
    path = vault.root / note.path
    path.write_bytes(path.read_bytes() + b"\nChanged.\n")
    view = organize.handle(vault, "view", {})
    assert view["runs"][0]["ratings"][0]["index"] is None
    with pytest.raises(MemoryFormatError, match="sampled note"):
        call("tools", op="grade", id=run["id"], rating=0, correct=True)
