"""History should only ever touch these disposable vaults and data directories."""

import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from pydantic import ValidationError
from test_web import request_json, request_raw

from aion_memory import history
from aion_memory.history import handle
from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault
from aion_memory.store import Vault
from aion_memory.web import create_app


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Vault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "Local"))
    monkeypatch.setenv("AION_HISTORY", "1")
    folder = tmp_path / "notes"
    folder.mkdir()
    return Vault(folder)


def save(vault: Vault, content: str, title: str = "Atlas") -> str:
    return vault.save_memory(title, content, "core", "high", ["example"], []).path


def test_history_is_opt_in(vault: Vault, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("AION_HISTORY")
    path = save(vault, "First")
    save(vault, "Final")
    assert handle(vault, {"action": "list", "path": path}) == {"enabled": False, "versions": []}
    with pytest.raises(MemoryFormatError, match="disabled"):
        handle(vault, {"action": "forget", "path": path})
    assert not (vault.root.parent / "Local").exists()
    monkeypatch.setenv("AION_HISTORY", "1")
    assert not handle(vault, {"action": "list", "path": path})["versions"]


def test_settings_override_environment_per_vault_and_user(
    vault: Vault, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    writer = Vault(vault.root)
    path = save(writer, "First")
    history.set_enabled(vault, False)
    assert not history.enabled(writer)
    save(writer, "Second")
    second_root = tmp_path / "other"
    second_root.mkdir()
    assert history.enabled(Vault(second_root))
    with monkeypatch.context() as other:
        other.setenv("LOCALAPPDATA", str(tmp_path / "Another user"))
        assert history.enabled(writer)
    monkeypatch.delenv("AION_HISTORY")
    history.set_enabled(vault, True)
    assert not history.enabled(Vault(second_root))
    assert history.enabled(Vault(vault.root))
    save(writer, "Third")
    assert len(handle(vault, {"action": "list", "path": path})["versions"]) == 1
    assert not list(vault.root.rglob("*.setting"))
    assert history._setting(vault).read_bytes() == b"on\n"


def test_bad_settings_do_not_enable_history(vault: Vault) -> None:
    history.set_enabled(vault, False)
    path = history._setting(vault)
    path.write_bytes(b"on\nextra")
    assert not history.enabled(vault)
    os.link(path, path.with_suffix(".other"))
    with pytest.raises(MemoryFormatError, match="plain"):
        history.set_enabled(vault, True)
    assert path.read_bytes() == b"on\nextra"


def test_settings_are_strict_and_desktop_only(vault: Vault) -> None:
    url = "/api/desktop/history/settings"
    browser = create_app(standalone_path=vault.root)
    payload = request_json(browser, "GET", "/api/status")[1]
    assert not payload["desktop"] and "history_enabled" not in payload
    assert request_raw(browser, "POST", url, json_body={"enabled": False})[0] in (404, 405)
    desktop = create_app(standalone_path=vault.root, desktop=True)
    status = request_json(desktop, "GET", "/api/status")[1]
    assert status["desktop"] and status["history_enabled"] and not status["desktop_capture"]
    for invalid in ({}, {"enabled": 0}, {"enabled": "true"}, {"enabled": False, "path": "x"}):
        assert request_raw(desktop, "POST", url, json_body=invalid)[0] == 400
    assert history.enabled(vault)
    assert request_json(desktop, "POST", url, json_body={"enabled": False}) == (
        200,
        {"enabled": False},
    )
    assert not request_json(desktop, "GET", "/api/status")[1]["history_enabled"]


def test_shared_setting_applies_to_other_writers_and_switch_expires_confirmation(
    vault: Vault, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.delenv("AION_HISTORY")
    shared = tmp_path / "shared"
    for folder in ("Sessions", "Memories"):
        (shared / folder).mkdir(parents=True)
    (shared / "Memory Index.md").write_text("# Shared", encoding="utf-8")
    writer = SharedVault(shared, "Codex")
    path = save(writer, "Original")
    app = create_app(shared_path=shared, standalone_path=vault.root, desktop=True)
    url = "/api/desktop/history"
    assert request_json(app, "POST", url + "/settings", json_body={"enabled": True})[0] == 200
    save(writer, "Updated")
    query = {"action": "list", "path": path}
    listing = request_json(app, "POST", url, json_body=query)[1]
    assert len(listing["versions"]) == 1
    for mode in ("standalone", "shared"):
        status = request_json(app, "POST", "/api/vault/switch", json_body={"mode": mode})[1]
        assert status["desktop"] and status["history_enabled"] == (mode == "shared")
    forget = {"action": "forget", "path": path, "expected": listing["expected"]}
    assert request_raw(app, "POST", url, json_body=forget)[0] == 400
    fresh = request_json(app, "POST", url, json_body=query)[1]
    assert fresh["versions"] == listing["versions"] and fresh["expected"] != listing["expected"]
    forget["expected"] = fresh["expected"]
    assert request_json(app, "POST", url, json_body=forget)[1]["versions"] == []


def test_restore_reversible_and_forget_only_one(vault: Vault) -> None:
    path = save(vault, "Old café")
    original = vault.read_memory(path)
    save(vault, "Old café")
    assert not handle(vault, {"action": "list", "path": path})["versions"]
    save(vault, "Updated")
    current = vault.read_memory(path)
    other = save(vault, "Other original", "Other")
    save(vault, "Other change", "Other")
    assert vault.search_memories("café") == []
    assert not list(vault.root.rglob("*.history"))

    first = handle(vault, {"action": "list", "path": path})
    assert len(first["versions"]) == 1 and "café" not in str(first)
    revision = first["versions"][0]["revision"]
    assert first["versions"][0]["bytes"] == len(original.markdown.encode())
    read = handle(vault, {"action": "read", "path": path, "revision": revision})
    assert read["markdown"] == original.markdown
    with pytest.raises(MemoryFormatError, match="Unknown"):
        handle(vault, {"action": "read", "path": other, "revision": revision})

    result = handle(
        vault,
        {"action": "restore", "path": path, "revision": revision, "expected": first["expected"]},
    )
    assert vault.read_memory(path) == original
    assert len(result["versions"]) == 2
    read = handle(
        vault, {"action": "read", "path": path, "revision": result["versions"][0]["revision"]}
    )
    assert read["markdown"] == current.markdown
    with pytest.raises(MemoryFormatError, match="List"):
        handle(vault, {"action": "forget", "path": path, "expected": first["expected"]})
    with pytest.raises(MemoryFormatError, match="entire"):
        handle(
            vault,
            {
                "action": "forget",
                "path": path,
                "expected": result["expected"],
                "revision": revision,
            },
        )
    empty = handle(vault, {"action": "forget", "path": path, "expected": result["expected"]})
    assert empty["versions"] == []
    assert vault.read_memory(path) == original
    assert handle(vault, {"action": "list", "path": other})["versions"]


def test_shared_legacy_fields_and_external_change(vault: Vault) -> None:
    for folder in ("Memories", "Sessions"):
        (vault.root / folder).mkdir()
    (vault.root / "Memory Index.md").write_text("# Overview", encoding="utf-8")
    path = "Sessions/2026-01-01 - Claude - First.md"
    original = "---\ndate: 2026-01-01\nassistant: Claude\nproject: Demo\n---\n# First\n\nPrior"
    (vault.root / path).write_text(original, encoding="utf-8")
    shared = SharedVault(vault.root, "Codex")
    shared.save_memory(shared.read_memory(path).title, "New", "episodic", "medium", [], [])
    listing = handle(shared, {"action": "list", "path": path})
    restore = {"action": "restore", "path": path, "revision": listing["versions"][0]["revision"]}
    with pytest.raises(MemoryFormatError, match="List"):
        handle(shared, restore)
    with (vault.root / path).open("a", encoding="utf-8") as stream:
        stream.write("Manual change")
    with pytest.raises(MemoryFormatError, match="List"):
        handle(shared, {**restore, "expected": listing["expected"]})
    assert shared.read_memory(path).content.endswith("Manual change")
    guard = handle(shared, {"action": "list", "path": path})["expected"]
    handle(shared, {**restore, "expected": guard})
    assert shared.read_memory(path).markdown == original
    for bad in ("Memory Index.md", "../note.md", "Sessions/../note.md"):
        with pytest.raises(MemoryFormatError):
            handle(shared, {"action": "list", "path": bad})
    with pytest.raises(ValidationError):
        handle(shared, {"action": "read", "path": path, "revision": "../note.md"})


def test_swapped_damaged_or_linked_archive_fails_closed(vault: Vault) -> None:
    path = save(vault, "First")
    save(vault, "Second")
    other = save(vault, "Other original", "Other")
    save(vault, "Other updated", "Other")
    current = vault.read_memory(path)
    file = history._archive(vault, current)
    valid = file.read_bytes()
    foreign = history._archive(vault, vault.read_memory(other))
    for damaged in (valid.replace(b"First", b"Third"), foreign.read_bytes()):
        file.write_bytes(damaged)
        with pytest.raises(MemoryFormatError, match="Damaged"):
            handle(vault, {"action": "list", "path": path})
        with pytest.raises(MemoryFormatError, match="Damaged"):
            save(vault, "Third")
        assert vault.read_memory(path) == current
    file.unlink()
    os.link(foreign, file)
    with pytest.raises(MemoryFormatError, match="plain"):
        handle(vault, {"action": "list", "path": path})


def test_stores_are_isolated_even_for_identical_notes(vault: Vault) -> None:
    path = save(vault, "Old")
    save(vault, "New")
    clone = vault.root.parent / "clone"
    clone.mkdir()
    second = Vault(clone)
    (clone / path).write_bytes((vault.root / path).read_bytes())
    assert not handle(second, {"action": "list", "path": path})["versions"]
    (vault.root / path).unlink()
    save(vault, "Different identity")
    assert not handle(vault, {"action": "list", "path": path})["versions"]


def test_version_limit_and_concurrent_writes(vault: Vault) -> None:
    path = save(vault, "Initial")
    with ThreadPoolExecutor(max_workers=4) as pool:
        assert set(pool.map(lambda n: save(vault, f"Update {n}"), range(25))) == {path}
    versions = handle(vault, {"action": "list", "path": path})["versions"]
    assert len(versions) == history.MAX_VERSIONS


def test_byte_limit_and_unsafe_storage(vault: Vault, monkeypatch: pytest.MonkeyPatch) -> None:
    path = save(vault, "Initial")
    monkeypatch.setattr(history, "MAX_BYTES", len(vault.read_memory(path).markdown.encode()) + 10)
    save(vault, "Intermediate")
    save(vault, "Final")
    assert len(handle(vault, {"action": "list", "path": path})["versions"]) == 1
    with pytest.raises(MemoryFormatError, match="limit"):
        save(vault, "x" * history.MAX_BYTES)
    assert vault.read_memory(path).content == "Final"
    monkeypatch.setenv("LOCALAPPDATA", str(vault.root / "unsafe"))
    with pytest.raises(MemoryFormatError, match="outside"):
        save(vault, "Should fail")
    assert not (vault.root / "unsafe").exists()
    assert vault.read_memory(path).content == "Final"
