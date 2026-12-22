"""Organizer integration tests use synthetic notes and disposable local settings."""

from __future__ import annotations

import json
import os
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any

import numpy as np
import pytest
from model2vec_rs import StaticModel
from test_web import request_raw

from aion_memory import embeddings, organize
from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault
from aion_memory.store import Vault
from aion_memory.web import create_app


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> SharedVault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "app"))
    root = tmp_path / "Aion"
    (root / "Memories").mkdir(parents=True)
    (root / "Sessions").mkdir()
    (root / "Memory Index.md").write_text("Do not index this", encoding="utf-8")
    (root / "Private.md").write_text("A secret", encoding="utf-8")
    return SharedVault(root, "Codex")


def view(vault: Vault) -> dict[str, Any]:
    return organize.handle(vault, "view", {})


def configure(vault: Vault, **settings: Any) -> dict[str, Any]:
    return organize.handle(
        vault, "settings", {"settings": settings, "expected": view(vault)["expected"]}
    )


def decide(vault: Vault, data: dict[str, Any], ident: str, outcome: str) -> dict[str, Any]:
    return organize.handle(
        vault, "decision", {"expected": data["expected"], "id": ident, "outcome": outcome}
    )


def test_living_pages_and_evidence(vault: SharedVault) -> None:
    assert not view(vault)["notes"]
    first = vault.save_memory(
        "Bikes",
        "Idea: Rent bicycles downtown.\n\nI believe cycling is safe.",
        "core",
        "medium",
        ["cycle"],
        [],
        "Atlas",
    ).path
    vault.save_memory(
        "Rentals",
        "**Outcome** More bicycles arrived.\n\n**Next step** Plan routes.",
        "episodic",
        "medium",
        [],
        [],
        "ATLAS",
    )
    vault.save_memory(
        "Wheels", "Store bicycle wheels indoors.", "core", "medium", ["decision"], [], "atlas"
    )
    vault.save_memory(
        "Example",
        "```\nI believe this is code.\n```\nA fact.",
        "core",
        "medium",
        [],
        [],
    )
    data = view(vault)
    assert len(data["notes"]) == 4
    assert len(data["projects"]) == 1 and data["projects"][0]["count"] == 3
    sections = data["projects"][0]["sections"]
    assert [s["label"] for s in sections] == ["Latest handoff", "Decisions", "Notes"]
    assert [data["quotes"][ref]["text"] for ref in sections[0]["refs"]] == [
        "**Outcome** More bicycles arrived.",
        "**Next step** Plan routes.",
    ]
    assert {t["title"] for t in data["topics"]} >= {"cycle", "bicycles"}
    assert {t["title"]: t["count"] for t in data["ideas"]} == {"Ideas": 1, "Beliefs": 1}
    for quote in data["quotes"]:
        note = data["notes"][quote["index"]]
        assert (
            quote["text"]
            == vault.read_memory(note["path"]).markdown.splitlines()[quote["line"] - 1]
        )
    assert "this is code" not in str(data["quotes"])
    file = vault.root / first
    file.write_text(
        file.read_text(encoding="utf-8").replace("downtown", "by the coast"), encoding="utf-8"
    )
    assert "by the coast" in str(view(vault)["quotes"])
    file.unlink()
    assert not view(vault)["ideas"]


def test_automatic_rules_and_review(vault: SharedVault) -> None:
    path = vault.save_memory(
        "Storage", "Back up all files.", "core", "medium", ["work"], [], "Atlas"
    ).path
    before = (vault.root / path).read_bytes()
    rules = [
        {
            "field": "project",
            "match": "atlas",
            "tags": ["#OPS"],
            "folder": "Work/Backup",
            "automatic": True,
        },
        {"field": "tag", "match": "work", "tags": ["office"], "folder": "Other", "automatic": True},
        {"field": "contains", "match": "Back up", "tags": ["ops", "monthly"], "folder": "Schedule"},
    ]
    data = configure(vault, rules=rules)
    expected = {"folder": "Work/Backup", "tags": ["work", "ops", "office"]}
    assert organize.labels(vault)[path] == expected
    proposal = data["suggestions"][0]
    assert proposal["tags"] == ["monthly"]
    rejected = decide(vault, data, proposal["id"], "reject")
    assert not rejected["suggestions"] and not view(vault)["suggestions"]
    assert organize.labels(vault)[path] == expected
    with pytest.raises(MemoryFormatError, match="changed"):
        decide(vault, data, proposal["id"], "accept")
    data = decide(vault, rejected, proposal["id"], "undo")
    accepted = decide(vault, data, proposal["id"], "accept")
    assert organize.labels(vault)[path] == {
        "folder": "Schedule",
        "tags": [*expected["tags"], "monthly"],
    }
    assert not accepted["suggestions"]
    decide(vault, accepted, proposal["id"], "undo")
    assert organize.labels(vault)[path] == expected
    assert (vault.root / path).read_bytes() == before
    configure(vault, rules=[])
    assert organize.labels(vault)[path] == {"folder": "Projects/Atlas", "tags": ["work"]}
    assert "Back up all files" not in organize._storage(vault).read_text(encoding="utf-8")


def test_stale_confirmation_and_scope(vault: SharedVault, tmp_path: Path) -> None:
    path = vault.save_memory("Older", "Text for old note.", "core", "low", [], []).path
    seconds = (datetime.now() - timedelta(days=51)).timestamp()
    os.utime(vault.root / path, (seconds, seconds))
    assert not view(vault)["notes"][0]["stale"]
    data = configure(vault, days=50)
    stale = data["notes"][0]["stale"]
    assert stale
    checked = decide(vault, data, stale, "current")
    assert not checked["notes"][0]["stale"]
    restored = decide(vault, checked, stale, "undo")
    assert restored["notes"][0]["stale"]
    other = tmp_path / "starter"
    other.mkdir()
    standalone = Vault(other)
    assert view(standalone)["settings"]["days"] == 90
    with pytest.raises(MemoryFormatError, match="changed"):
        decide(standalone, restored, stale, "current")
    (vault.root / path).write_text("A completely different note", encoding="utf-8")
    with pytest.raises(MemoryFormatError, match="changed"):
        decide(vault, restored, stale, "current")
    assert not view(vault)["history"]


def test_model_selection_and_evidence(vault: SharedVault, monkeypatch: pytest.MonkeyPatch) -> None:
    body = "Mountain bicycles gravel wheels brake levers endurance cycling hills."
    path = vault.save_memory("Bicycle", body, "core", "medium", ["sports"], []).path
    target = vault.save_memory("Bicycles", body, "core", "medium", [], []).path
    data = view(vault)
    item = data["suggestions"][0]
    assert item["tags"] == ["sports"] and data["notes"][item["source"]]["path"] == path
    assert data["notes"][item["index"]]["path"] == target
    assert not configure(vault, model="rules")["suggestions"]
    example = {
        "field": "similar",
        "match": "bicycles gravel wheels brake",
        "automatic": True,
        "tags": ["riding"],
    }
    assert all("riding" in n["tags"] for n in configure(vault, rules=[example])["notes"])
    monkeypatch.setattr(embeddings, "_model", lambda: None)
    off = configure(vault, model="potion", rules=[example])
    assert not off["available"] and "riding" not in off["notes"][0]["tags"]

    # Exercise real Model2Vec inference with tiny synthetic weights and no downloads.
    tokenizer = {
        "version": "1.0",
        "normalizer": {"type": "Lowercase"},
        "pre_tokenizer": {"type": "Whitespace"},
        "model": {
            "type": "WordLevel",
            "vocab": {"[UNK]": 0, "gravel": 1, "wheels": 2, "cycling": 3},
            "unk_token": "[UNK]",
        },
    }
    engine = StaticModel.from_arrays(
        json.dumps(tokenizer),
        np.array([[0, 0], [1, 0], [1, 0], [1, 0]], dtype=np.float32),
        normalize=True,
    )
    monkeypatch.setattr(embeddings, "_model", lambda: engine)
    working = view(vault)
    assert working["available"] and "riding" in working["notes"][0]["tags"]
    assert working["suggestions"][0]["tags"] == ["sports"]


def test_untagged_starter_and_topic_passage(vault: SharedVault, tmp_path: Path) -> None:
    root = tmp_path / "Standalone"
    root.mkdir()
    starter = Vault(root)
    for title in ("Orchard layout", "Orchard trees"):
        starter.save_memory(
            title, "Site plan.\n\nPlant apricots in April.", "core", "medium", [], []
        )
    data = view(starter)
    assert len(data["suggestions"]) == 2
    assert all(row["tags"] == ["orchard"] for row in data["suggestions"])
    topic = next(t for t in data["topics"] if t["title"] == "apricots")
    assert all("apricots" in data["quotes"][ref]["text"] for ref in topic["sections"][0]["refs"])
    ident = data["suggestions"][0]["id"]
    decide(starter, data, ident, "accept")
    assert view(starter)["history"] and not view(vault)["history"]


def test_rules_refresh_and_decisions_expire(vault: SharedVault) -> None:
    configure(
        vault,
        model="rules",
        rules=[
            {"field": "contains", "match": "submit", "tags": ["idea"], "automatic": True},
            {"field": "contains", "match": "submit", "folder": "Queue"},
        ],
    )
    path = vault.save_memory("Deadline", "Submit the report.", "core", "low", [], []).path
    data = view(vault)
    assert data["ideas"][0]["title"] == "Ideas"
    decide(vault, data, data["suggestions"][0]["id"], "accept")
    assert organize.labels(vault)[path] == {"folder": "Queue", "tags": ["idea"]}
    (vault.root / path).write_text("Report sent.", encoding="utf-8")
    assert not view(vault)["history"] and not view(vault)["ideas"]
    assert organize.labels(vault)[path] == {"folder": "Notes", "tags": []}


def test_reject_forged_operations_and_damaged_state(vault: SharedVault) -> None:
    for settings in (
        {"model": "https://example.org"},
        {"days": True},
        {"rules": [{"field": "tag", "match": "foo", "folder": "../../file"}]},
        {"rules": [{"field": "project", "match": "foo", "tags": ["bad tag"]}]},
    ):
        with pytest.raises(MemoryFormatError):
            configure(vault, **settings)
    with pytest.raises(MemoryFormatError):
        decide(vault, view(vault), "made-up", "accept")
    assert not organize._storage(vault).exists()
    configure(vault, model="rules")
    target = organize._storage(vault)
    target.write_bytes(b"damaged")
    with pytest.raises(MemoryFormatError, match="Damaged"):
        view(vault)
    assert target.read_bytes() == b"damaged"


def test_organizer_api(vault: SharedVault) -> None:
    app = create_app(shared_path=vault.root)
    path = "/api/organize/view"
    assert request_raw(app, "POST", path, json_body={})[0] == 403
    headers = {"x-aion-local": "1"}
    status, reply, _ = request_raw(app, "POST", path, headers=headers, json_body={})
    assert status == 200 and reply["cache-control"] == "no-store"
    assert (
        request_raw(
            app, "POST", path, headers={**headers, "origin": "https://example.org"}, json_body={}
        )[0]
        == 403
    )
    assert (
        request_raw(app, "POST", path, headers=headers, json_body={"path": "../Private.md"})[0]
        == 400
    )
    desktop = create_app(shared_path=vault.root, desktop=True)
    assert request_raw(desktop, "POST", path, json_body={})[0] == 200
