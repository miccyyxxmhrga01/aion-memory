"""Exercise real API contracts against temporary notes, with and without embeddings."""

import base64
import json
from pathlib import Path

import pytest
from test_web import request_json, request_raw

from aion_memory import automatic, embeddings, knowledge
from aion_memory.shared import SharedVault
from aion_memory.store import Vault
from aion_memory.web import create_app


@pytest.fixture
def library(tmp_path: Path) -> SharedVault:
    root = tmp_path / "AI Memory"
    (root / "Memories").mkdir(parents=True)
    (root / "Sessions").mkdir()
    (root / "Memory Index.md").write_text("Index only, no discovery.", encoding="utf-8")
    return SharedVault(root, "Codex")


def test_passages_and_updates(library: SharedVault, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("LOCALAPPDATA", str(library.root.parent))
    path = library.save_memory(
        "Launch",
        "Introductory text.\n\nResume workers after a reboot.",
        "core",
        "high",
        ["Jobs"],
        [],
        "Atlas",
    ).path
    ask = knowledge.Question(
        query="How do workers resume?", project="atlas", tag="#JOBS", assistant="codex"
    )
    result = knowledge.ask(library, ask)
    assert result["mode"] == "keyword"
    assert result["answer"] == "[1] Resume workers after a reboot."
    source = result["sources"][0]
    raw = (library.root / path).read_text(encoding="utf-8")
    assert source["path"] == path and raw.splitlines()[source["line"] - 1] == source["excerpt"]
    assert not library.search_memories("workers absent")
    assert knowledge.ask(library, ask.model_copy(update={"project": "other"}))["sources"] == []
    (library.root / path).write_text(raw.replace("workers", "editors"), encoding="utf-8")
    assert "editors" in knowledge.ask(library, ask)["answer"]
    (library.root / path).unlink()
    assert knowledge.ask(library, ask)["status"] == "no_evidence"


def test_semantic_matches_and_abstention(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    vault = Vault(tmp_path)
    vault.save_memory("Parking", "The car is in the garage.", "core", "high", [], [])
    vault.save_memory("Other", "Strawberry desserts.", "core", "high", [], [])
    query = knowledge.Question(query="Where is my vehicle?")
    assert not vault.search_memories("vehicle")
    monkeypatch.setattr(
        embeddings,
        "similarities",
        lambda q, docs: [0.6 if "car" in doc else 0.1 for doc in docs],
    )
    result = knowledge.ask(vault, query)
    assert result["mode"] == "hybrid"
    assert result["answer"] == "[1] The car is in the garage."
    keyword = knowledge.ask(vault, knowledge.Question(query="vehicle", mode="keyword"))
    assert keyword["status"] == "no_evidence" and keyword["answer"] is None
    assert not keyword["sources"]


def test_model_setup_and_fallback(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    folder = embeddings.location()
    folder.mkdir(parents=True)
    for name in embeddings.FILES:
        (folder / name).write_bytes(b"invalid")
    monkeypatch.setattr(embeddings.urllib.request, "urlopen", lambda *a, **kw: pytest.fail())
    assert embeddings.similarities("query", ["text"]) is None


def test_related_separates_explicit_links(library: SharedVault) -> None:
    def save(title: str, links: list[str]) -> str:
        return library.save_memory(
            title, "Deploy support", "core", "high", ["deploy"], links, "Atlas"
        ).path

    first = save("Release", [])
    second = save("Milestone", [first])
    third = save("Test", [second])
    other = save("Build", [])
    before = {n.path: n.markdown for n, _ in library._scan()}
    result = knowledge.related(library, knowledge.Related(path=second))
    assert result["outgoing"] == [first]
    assert result["backlinks"] == [third]
    assert [s["path"] for s in result["suggestions"]] == [other]
    assert "same_project" in result["suggestions"][0]["reasons"]
    assert {n.path: n.markdown for n, _ in library._scan()} == before


def test_insights_over_full_vault(library: SharedVault) -> None:
    for n in range(83):
        (library.root / "Memories" / f"Note {n}.md").write_text(
            "---\nproject: Atlas\nassistant: Codex\n---\n"
            + ("Giraffe patterns" if n < 2 else "Waterfall patterns"),
            encoding="utf-8",
        )
    path = library.save_memory(
        "Report",
        "**Outcome**  The report is ready.\n\n**Next step**  Review it.",
        "episodic",
        "high",
        ["outputs"],
        [],
        "ATLAS",
    ).path
    results = knowledge.insights(library, knowledge.Scope(project="atlas"))
    assert results["authors"] == {"Codex": 84}
    assert results["total"] == sum(results["last_edits_by_day"].values()) == 84
    assert len(results["projects"]) == 1 and results["projects"][0]["count"] == 84
    assert results["projects"][0]["summary"][1]["path"] == path
    assert results["topics"][0]["topic"] == "giraffe"


def test_api_scope_and_validation(library: SharedVault, tmp_path: Path) -> None:
    standalone = tmp_path / "starter"
    standalone.mkdir()
    app = create_app(shared_path=library.root, standalone_path=standalone)
    path = library.save_memory("Cache", "Use a unique cache.", "core", "medium", [], []).path
    query = {"query": "cache", "mode": "keyword"}
    url = "/api/knowledge/ask"
    status, headers, data = request_raw(app, "POST", url, json_body=query)
    assert status == 200 and headers["cache-control"] == "no-store"
    assert json.loads(data)["sources"][0]["path"] == path
    for invalid in (
        {"query": " "},
        {"query": "x", "since": "2020-02-03", "until": "2018-01-01"},
        {**query, "limit": 1000},
        {**query, "untrusted": "test"},
    ):
        assert request_json(app, "POST", url, json_body=invalid)[0] == 400
    assert request_raw(app, "POST", url, raw_body=b"x" * 8193)[0] == 400
    assert request_raw(app, "POST", url, headers={"origin": "https://example.com"})[0] == 403
    assert request_json(app, "POST", "/api/knowledge/related", json_body={"path": "../x"})[0] == 404
    assert request_json(app, "POST", "/api/knowledge/insights", json_body={})[1]["total"] == 1
    request_json(app, "POST", "/api/vault/switch", json_body={"mode": "standalone"})
    assert request_json(app, "POST", url, json_body=query)[1]["sources"] == []


def test_private_operations_only_over_desktop(
    library: SharedVault, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    monkeypatch.setenv("AION_HISTORY", "1")
    browser = create_app(shared_path=library.root)
    desktop = create_app(shared_path=library.root, desktop=True)
    prefix = "/api/desktop/"
    for endpoint in ["import/preview", "import/promote", "history"]:
        assert request_raw(browser, "POST", prefix + endpoint, json_body={})[0] in (404, 405)
    automatic.set_enabled(library, True)
    raw = {"name": "test.md", "content": base64.b64encode(b"Do not retain raw pineapple").decode()}
    status, preview = request_json(desktop, "POST", prefix + "import/preview", json_body=raw)
    assert status == 200 and "pineapple" in preview["entries"][0]["text"]
    assert not list(library._scan())
    approval = {
        "title": "Project colors",
        "fact": "Atlas uses blue highlights in the editor.",
        "category": "decision",
        "source": preview["entries"][0]["source"],
        "approved": True,
    }
    status, saved = request_json(desktop, "POST", prefix + "import/promote", json_body=approval)
    assert status == 200 and saved["status"] == "created"
    path = saved["path"]
    assert "pineapple" not in library.read_memory(path).markdown
    assert "pineapple" not in request_raw(desktop, "GET", "/api/context-pack")[2].decode()
    library.save_memory("Project colors", "Green highlights.", "core", "medium", [], [])
    listing = request_json(
        desktop, "POST", prefix + "history", json_body={"action": "list", "path": path}
    )
    assert listing[0] == 200 and len(listing[1]["versions"]) == 1
    assert not library.search_memories("blue")
