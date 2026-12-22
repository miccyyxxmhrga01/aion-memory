"""Only isolated archives, synthetic exports and mocked connectors."""

import base64
import json
import os
from pathlib import Path
from typing import Any

import pytest

from aion_memory import sources, sources_local, sources_online
from aion_memory.notes import MemoryFormatError
from aion_memory.store import Vault


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Vault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    path = tmp_path / "vault"
    path.mkdir()
    return Vault(path)


def act(vault: Vault, action: str, **kwargs: Any) -> Any:
    return sources.handle(vault, action, kwargs)


def upload(vault: Vault, data: Any, name: str = "chat.json") -> Any:
    raw = data if isinstance(data, bytes) else json.dumps(data).encode()
    content = base64.b64encode(raw).decode()
    result = act(vault, "file", name=name, content=content)
    return act(vault, "read", id=result["id"])


def test_live_persistence_exclusion_and_isolation(vault: Vault, tmp_path: Path) -> None:
    messages = [{"role": "user", "text": "Hello"}, {"role": "assistant", "text": "Café"}]

    def send() -> Any:
        return sources.insert_live(vault, "thread", "CLI", messages)

    item = send()
    assert not send()["changed"]
    assert len(sources.summaries(Vault(vault.root))) == 1
    original = act(vault, "read", id=item["id"])["turns"]
    assert original[1]["parent"] == original[0]["turn"] and original[0]["sent"]
    messages.append({"role": "user", "text": "Thanks"})
    assert send()["changed"]
    assert act(vault, "read", id=item["id"])["turns"][:2] == original
    assert sources.search(vault, "CAFÉ", role="assistant")[0]["turn"] == original[1]["turn"]
    assert not sources.search(vault, "CAFÉ", role="user")
    assert not sources.search(vault, "Hello", role="assistant")
    assert not list(vault.root.rglob("*.md"))
    other = tmp_path / "other"
    other.mkdir()
    assert not sources.summaries(Vault(other))
    act(vault, "exclude", id=item["id"])
    assert send()["excluded"]
    assert not sources.search(vault, "")
    assert act(vault, "list")["excluded"][0]["id"] == item["id"]
    act(vault, "allow", id=item["id"])
    assert send()["changed"]
    act(vault, "remove", id=act(vault, "list")["batches"][0]["id"])
    assert not sources.summaries(vault)


def test_chat_branches_and_dates(vault: Vault) -> None:
    def node(role: str, text: str, parent: str = "") -> dict[str, Any]:
        return {
            "parent": parent,
            "message": {
                "author": {"role": role},
                "create_time": 1700000000,
                "content": {"parts": [text]},
            },
        }

    data = [
        {
            "title": "Branches",
            "mapping": {
                "h": node("system", "hidden"),
                "a": node("user", "Why?"),
                "b": node("assistant", "First", "a"),
                "c": node("assistant", "Second", "a"),
            },
            "current_node": "c",
        }
    ]
    page = upload(vault, data)
    turns = page["turns"]
    assert page["source"] == "ChatGPT" and len(turns) == 3
    assert turns[1]["parent"] == turns[2]["parent"] == turns[0]["turn"]
    assert turns[0]["sent"].startswith("2023-11-14")
    assert upload(vault, data)["id"] == page["id"]
    assert len(sources.summaries(vault)) == 1


@pytest.mark.parametrize(
    ("content", "name", "source", "text", "role"),
    [
        (
            {
                "chat_messages": [
                    {
                        "sender": "assistant",
                        "content": [
                            {"type": "thinking", "text": "hide"},
                            {"type": "text", "text": "Keep"},
                        ],
                    }
                ]
            },
            "claude.json",
            "Claude",
            "Keep",
            "assistant",
        ),
        (
            {"contents": [{"role": "model", "parts": [{"text": "Hello"}]}]},
            "g.json",
            "Gemini",
            "Hello",
            "assistant",
        ),
        (
            {
                "chats": {
                    "list": [
                        {
                            "type": "personal_chat",
                            "messages": [
                                {"from": "Ada", "text": ["A", {"type": "bold", "text": "B"}]}
                            ],
                        }
                    ]
                }
            },
            "result.json",
            "Telegram",
            "AB",
            "user",
        ),
        (
            {
                "channel": {"name": "testing"},
                "messages": [{"author": {"name": "Lou"}, "content": "A"}],
            },
            "channel.json",
            "Discord",
            "A",
            "user",
        ),
        (
            b"ID,Timestamp,Contents,Attachments\n10,2026-01-01,Hi,\n",
            "messages.csv",
            "Discord",
            "Hi",
            "user",
        ),
        (b"12/22/26, 9:00 AM - Ada: A\nB\n", "chat.txt", "WhatsApp", "A\nB", "user"),
        (b"[12.2.2026, 10:22:16] Ada: Text", "chat.txt", "WhatsApp", "Text", "user"),
        (b"hello\n\nthere", "note.md", "Markdown", "hello\n\nthere", "document"),
    ],
)
def test_formats(vault: Vault, content: Any, name: str, source: str, text: str, role: str) -> None:
    page = upload(vault, content, name)
    assert page["source"] == source
    assert page["turns"][0]["text"] == text
    assert page["turns"][0]["role"] == role


def test_paged_full_text(vault: Vault) -> None:
    page = upload(vault, [{"role": "user", "text": str(n)} for n in range(501)])
    assert page["count"] == 501 and len(page["turns"]) == 50
    hit = sources.search(vault, "500")[0]
    assert act(vault, "read", id=hit["id"], turn=hit["turn"])["offset"] == 500
    results = act(vault, "search", role="user", offset=50)
    assert len(results) == 51 and results[0]["pos"] == 50


def test_changed_binary_does_not_destroy_archive(vault: Vault, tmp_path: Path) -> None:
    chosen = tmp_path / "selected"
    chosen.mkdir()
    path = chosen / "document.txt"
    path.write_text("First")
    act(vault, "folder", path=str(chosen))
    batch = act(vault, "list")["batches"][0]["id"]
    path.write_bytes(b"unexpected\x00binary")
    assert act(vault, "poll", id=batch)["skipped"] == 1
    assert sources.search(vault, "First")


def test_links_are_skipped(vault: Vault, tmp_path: Path) -> None:
    chosen = tmp_path / "selected"
    chosen.mkdir()
    external = tmp_path / "external"
    external.mkdir()
    (external / "outside.md").write_text("Outside")
    try:
        (chosen / "redirect").symlink_to(external, target_is_directory=True)
    except OSError:
        if os.name != "nt":
            raise
        # Unprivileged Windows accounts may create junctions, but not symlinks.
        from importlib import import_module

        import_module("_winapi").CreateJunction(str(external), str(chosen / "redirect"))
    assert not act(vault, "folder", path=str(chosen))["changed"]
    with pytest.raises(MemoryFormatError):
        act(vault, "folder", path=str(chosen / "redirect"))


def test_folder(vault: Vault, tmp_path: Path) -> None:
    for invalid in (vault.root, tmp_path, tmp_path / "missing", Path("relative")):
        with pytest.raises(MemoryFormatError):
            act(vault, "folder", path=str(invalid))
    watched = tmp_path / "chosen"
    watched.mkdir()
    outside = tmp_path / "outside.txt"
    outside.write_text("outside")
    os.link(outside, watched / "linked.txt")
    (watched / ".hidden.txt").write_text("hidden")
    (watched / "nested").mkdir()
    path = watched / "nested" / "chosen.md"
    path.write_text("first")
    assert act(vault, "folder", path=str(watched))["changed"] == 1
    batch = act(vault, "list")["batches"][0]["id"]
    assert not act(vault, "poll", id=batch)["changed"]
    path.write_text("changed")
    assert act(vault, "poll", id=batch)["changed"] == 1
    assert not sources.search(vault, "first")
    assert len(sources.search(vault, "changed")) == 1
    act(vault, "remove", id=batch)
    with pytest.raises(MemoryFormatError):
        act(vault, "poll", id=batch)
    assert path.read_text() == "changed"


def test_git_and_ocr(vault: Vault, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    log = "\x1eabc123\x00Ada\x002026-01-01T12:30:00Z\x00First\n\x00\npath.txt\n"
    monkeypatch.setattr(sources_local, "git_log", lambda root: log)
    act(vault, "git", path=str(repo))
    assert sources.search(vault, "path.txt")[0]["author"] == "Ada"
    monkeypatch.setattr("aion_memory.sources_parse.ocr", lambda data: "Image text")
    assert upload(vault, b"image", "test.png")["turns"][0]["text"] == "Image text"


def test_provider_imports(vault: Vault, monkeypatch: pytest.MonkeyPatch) -> None:
    paths = []

    def get(api: Any, path: str) -> Any:
        paths.append(path)
        if api.host == "readwise.io":
            if "pageCursor" not in path:
                return {"results": [], "nextPageCursor": "next"}
            return {
                "results": [
                    {
                        "user_book_id": 1,
                        "title": "Book",
                        "highlights": [{"text": "highlight", "id": 5, "note": "annotation"}],
                    }
                ]
            }
        if api.host == "docs.googleapis.com":
            return {
                "title": "Document",
                "tabs": [
                    {
                        "documentTab": {
                            "body": {
                                "content": [
                                    {
                                        "paragraph": {
                                            "elements": [{"textRun": {"content": "document text"}}]
                                        }
                                    }
                                ]
                            }
                        }
                    }
                ],
            }
        if "/pages/" in path:
            return {"properties": {"title": {"title": [{"plain_text": "Page"}]}}}
        return {
            "results": [
                {"type": "paragraph", "paragraph": {"rich_text": [{"plain_text": "block"}]}}
            ],
            "has_more": False,
        }

    monkeypatch.setattr(sources_online._Reader, "get", get)
    for source, target, expected in [
        ("Notion", "a" * 32, "block"),
        ("Google Docs", "id", "document text"),
        ("Readwise", "", "annotation"),
    ]:
        act(vault, "online", source=source, target=target, token="temporary-token")
        assert sources.search(vault, expected)[0]["source"] == source
    assert paths[-1] == "/api/v2/export/?pageCursor=next"
    assert b"temporary-token" not in sources._path(vault).read_bytes()
    with pytest.raises(MemoryFormatError):
        act(vault, "online", source="Google Docs", target="https://invalid", token="never-saved")
