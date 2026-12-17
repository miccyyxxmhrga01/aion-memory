from __future__ import annotations

import os
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from pathlib import Path

import pytest
import yaml
from pydantic import ValidationError

from aion_memory.notes import FOLDERS, MemoryFormatError, stem_for
from aion_memory.store import Vault


@pytest.fixture
def vault(tmp_path: Path) -> Vault:
    root = tmp_path / "Vault"
    root.mkdir()
    return Vault(root)


def test_env(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("OBSIDIAN_VAULT_PATH", raising=False)
    with pytest.raises(ValueError, match="OBSIDIAN_VAULT_PATH"):
        Vault.from_env()
    monkeypatch.setenv("OBSIDIAN_VAULT_PATH", str(tmp_path))
    assert Vault.from_env().root == tmp_path.resolve()


def test_schema_create_update_and_links(vault: Vault) -> None:
    for kind, folder in FOLDERS.items():
        s = vault.save_memory(
            "Ridge",
            "Trail [[Atlas|map]]",
            kind,
            "medium",
            ["#Review", "review", "work/design"],
            ["Atlas", "Moon", "[[Moon]]"],
        )
        assert s.path == folder + "/Ridge.md"
        n = vault.read_memory(s.path)
        assert n.content.endswith("## Related\n\n- [[Moon]]")
        front = yaml.safe_load(n.markdown.split("---\n")[1])
        assert set(front) == {"id", "type", "created", "updated", "importance", "tags"}
        assert front["tags"] == ["review", "work/design"]
        assert front["type"] == kind and front["created"] == front["updated"] == date.today()
        f = vault.root / s.path
        f.write_text(n.markdown.replace(str(date.today()), "2020-01-01"), encoding="utf-8")
        change = vault.save_memory("ridge", "Revised", kind, "high", [], ["03_Entities/Moon.md"])
        assert change.metadata.id == n.metadata.id
        assert change.metadata.created == date(2020, 1, 1)
        assert change.metadata.updated == date.today()
        assert change.path == s.path
        assert (
            vault.read_memory(s.path).content == "Revised\n\n## Related\n\n- [[03_Entities/Moon]]"
        )
    assert len({x.metadata.id for x in vault.list_recent_memories()}) == 3


def test_ranking_filters_and_snippets(vault: Vault) -> None:
    m = vault.save_memory("Night atlas", "Short brief", "entity", "high", ["Active", "project"], [])
    n = vault.save_memory("On site", "Long " * 90 + "night atlas café", "episodic", "low", [], [])
    hits = vault.search_memories("NIGHT ATLAS")
    assert [h.path for h in hits] == [m.path, n.path]
    assert hits[0].score > hits[1].score
    assert "night atlas" in hits[1].snippet and len(hits[1].snippet) <= 212
    assert vault.search_memories("CAFÉ", "episodic")[0].path == n.path
    assert vault.search_memories("importance: high", tag="#ACTIVE")[0].path == m.path
    assert vault.search_memories(m.metadata.id)[0].path == m.path
    assert len(vault.search_memories("", tag="project")) == 1
    assert not vault.search_memories("night", "core")
    assert not vault.search_memories("night missing")


def test_recent_manual_edit_and_limit(vault: Vault) -> None:
    for i in range(12):
        s = vault.save_memory(f"Note {i}", "Body", "core", "medium", [], [])
        os.utime(vault.root / s.path, (1600000000 + i, 1600000000 + i))
    assert len(vault.list_recent_memories()) == 10
    assert vault.list_recent_memories(1)[0].title == "Note 11"
    p = vault.root / "01_Core_Memory/Note 0.md"
    p.write_text(p.read_text(encoding="utf-8") + "Manual update", encoding="utf-8")
    assert vault.list_recent_memories(1)[0].title == "Note 0"
    assert vault.search_memories("manual")[0].title == "Note 0"
    for invalid in [0, -1, 101]:
        with pytest.raises(ValueError):
            vault.list_recent_memories(invalid)


@pytest.mark.parametrize(
    "path",
    [
        "../outside.md",
        "/etc/passwd",
        r"C:\secrets.md",
        r"\\server\share\one.md",
        "01_Core_Memory/../../outside.md",
        r"01_Core_Memory/..\outside.md",
        "00_System/Dashboard.md",
        ".obsidian/app.json",
        "01_Core_Memory/CON.md",
        "03_Entities/test.md:secret.md",
        "03_Entities/.hidden.md",
        "03_Entities/one.txt",
    ],
)
def test_path_boundary(vault: Vault, path: str) -> None:
    with pytest.raises(MemoryFormatError):
        vault.read_memory(path)


@pytest.mark.parametrize(
    "title",
    ["../note", r"..\note", r"C:\notes\foo", "/root", "..", "  ", "abc\nYAML", "abc\x00test"],
)
def test_reject_bad_title(vault: Vault, title: str) -> None:
    with pytest.raises(MemoryFormatError):
        vault.save_memory(title, "ok", "entity", "low", [], [])


def test_windows_filenames_and_collisions(vault: Vault) -> None:
    titles = [
        "con",
        "NUL.txt",
        "LPT1",
        "Review: plans",
        "Review? plans",
        "北" * 80,
        "Orbit / review",
    ]
    results = [vault.save_memory(t, "Body", "entity", "medium", [], []) for t in titles]
    assert len({item.path for item in results}) == len(titles)
    for result in results:
        assert stem_for(result.title) == result.title
        assert len(result.title.encode()) <= 120
        assert vault.read_memory(result.path).content == "Body"


def test_invalid_writes_keep_old_bytes(vault: Vault) -> None:
    m = vault.save_memory("Safe", "Original", "core", "low", [], [])
    f = vault.root / m.path
    before = f.read_bytes()
    for tags, links in [(["bad tag"], []), ([], ["../other"]), ([], ["x]]\n# bad"])]:
        with pytest.raises((MemoryFormatError, ValidationError)):
            vault.save_memory("Safe", "New", "core", "low", tags, links)
        assert f.read_bytes() == before
    with pytest.raises(MemoryFormatError):
        vault.save_memory("Safe", "---\nid: abc\n---", "core", "low", [], [])
    assert f.read_bytes() == before


@pytest.mark.parametrize("bad", ["Freehand text", "---\ntype: [bad\n---\n", "---\nid: raw\n---\nx"])
def test_unmanaged_file_never_overwritten(vault: Vault, bad: str) -> None:
    path = vault.root / "03_Entities/Private.md"
    path.write_text(bad, encoding="utf-8")
    with pytest.raises(MemoryFormatError):
        vault.save_memory("Private", "changed", "entity", "medium", [], [])
    assert path.read_text(encoding="utf-8") == bad
    assert not vault.list_recent_memories()


def test_hardlink_boundary(vault: Vault, tmp_path: Path) -> None:
    target = tmp_path / "outside.md"
    target.write_text("Unmanaged", encoding="utf-8")
    (vault.root / "01_Core_Memory/Outside.md").hardlink_to(target)
    with pytest.raises(MemoryFormatError, match="plain vault"):
        vault.read_memory("01_Core_Memory/Outside.md")
    with pytest.raises(MemoryFormatError, match="plain vault"):
        vault.save_memory("Outside", "data", "core", "low", [], [])
    assert target.read_text(encoding="utf-8") == "Unmanaged"


def test_directory_link_boundary(vault: Vault, tmp_path: Path) -> None:
    folder = vault.root / "03_Entities"
    folder.rmdir()
    outside = tmp_path / "outside"
    outside.mkdir()
    if os.name == "nt":
        import _winapi

        _winapi.CreateJunction(str(outside), str(folder))
    else:
        folder.symlink_to(outside, target_is_directory=True)
    try:
        with pytest.raises(MemoryFormatError):
            vault.save_memory("Outside", "data", "entity", "low", [], [])
        assert list(outside.iterdir()) == []
    finally:
        if os.name == "nt":
            folder.rmdir()
        else:
            folder.unlink()


def test_concurrent_updates_keep_one_id(vault: Vault) -> None:
    def save(index: int) -> str:
        return vault.save_memory("Shared", str(index), "core", "high", [], []).metadata.id

    with ThreadPoolExecutor(max_workers=4) as pool:
        assert len(set(pool.map(save, range(8)))) == 1
    assert len(vault.list_recent_memories()) == 1
    assert not list(vault.root.rglob("*.tmp"))
