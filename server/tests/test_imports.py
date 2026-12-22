"""Exercise imports with synthetic file bytes and isolated vaults only."""

import asyncio
import base64
import json
from io import BytesIO
from pathlib import Path
from typing import Any
from zipfile import ZIP_DEFLATED, ZipFile

import httpx2
import pytest
from pypdf import PdfWriter
from pypdf.generic import DecodedStreamObject, DictionaryObject, NameObject

from aion_memory import automatic, imports
from aion_memory.notes import MemoryFormatError
from aion_memory.shared import SharedVault, note_details
from aion_memory.store import Vault
from aion_memory.web import create_app


def upload(name: str, content: bytes) -> dict[str, str]:
    return {"name": name, "content": base64.b64encode(content).decode("ascii")}


def chat(data: Any) -> dict[str, Any]:
    return imports.preview(upload("example.json", json.dumps(data).encode()))


def test_chatgpt_active_branch_and_authorship() -> None:
    def node(parent: str | None, role: str, message: str) -> dict[str, Any]:
        return {
            "parent": parent,
            "message": {
                "author": {"role": role},
                "content": {"content_type": "text", "parts": [message]},
            },
        }

    data = chat([{
        "mapping": {
            "a": node(None, "system", "Hidden setup"),
            "b": node("a", "user", "A question"),
            "c": node("b", "assistant", "Replaced"),
            "d": node("b", "assistant", "Visible reply"),
        },
        "current_node": "d",
    }])
    assert data == {
        "format": "json",
        "entries": [
            {"source": "ChatGPT · user", "role": "user", "text": "A question"},
            {"source": "ChatGPT · assistant", "role": "assistant", "text": "Visible reply"},
        ],
        "truncated": False,
    }
    with pytest.raises(MemoryFormatError):
        chat({"mapping": {"a": node("a", "user", "Loop")}, "current_node": "a"})


def test_chat_text_parts_only() -> None:
    data = chat([
        {"chat_messages": [
            {"sender": "human", "text": "Hi"},
            {"sender": "assistant", "content": [
                {"type": "thinking", "text": "Hidden"},
                {"type": "text", "text": "Hello"},
            ]},
        ]},
        {"messages": [
            {"role": "user", "content": "Hidden",
             "metadata": {"is_visually_hidden_from_conversation": True}},
            {"role": "tool", "content": "Hidden"},
            {"role": "assistant", "channel": "analysis", "content": "Hidden"},
            {"role": "user", "content": "Visible"},
            {"role": "model", "parts": [{"thought": True, "text": "Hidden"}, {"text": "Yes"}]},
            {"role": "Third party", "text": "OK"},
        ]},
        {"from": "gpt", "value": "Goodbye"},
    ])
    assert [(e["source"], e["text"]) for e in data["entries"]] == [
        ("Claude · user", "Hi"), ("Claude · assistant", "Hello"),
        ("JSON · user", "Visible"), ("JSON · assistant", "Yes"),
        ("JSON · other", "OK"), ("JSON · assistant", "Goodbye"),
    ]


def test_utf8_document_and_preview_limits() -> None:
    raw = "# Café\r\n\r\nSecond paragraph".encode("utf-8-sig")
    docs = imports.preview(upload("Notes.MD", raw))
    assert docs["format"] == "md"
    assert docs["entries"] == [
        {"role": "document", "source": "Markdown", "text": "# Café"},
        {"role": "document", "source": "Markdown", "text": "Second paragraph"},
    ]
    long = imports.preview(upload("Draft.txt", b"x" * imports.MAX_BYTES))
    assert long["truncated"] and len(long["entries"][0]["text"]) == imports.MAX_CHARS
    chat_data = chat([{"role": "user", "text": "Text"}] * (imports.MAX_ENTRIES + 1))
    assert chat_data["truncated"] and len(chat_data["entries"]) == imports.MAX_ENTRIES
    with pytest.raises(MemoryFormatError):
        imports.preview(upload("Draft.txt", b"x" * (imports.MAX_BYTES + 1)))


@pytest.mark.parametrize(
    "request_data",
    [
        {"name": "secret.txt", "content": "secret!"},
        {"name": "notes.md", "content": "eA==", "path": "secret"},
        upload("C:\\secret.txt", b"x"), upload("../secret.txt", b"x"),
        upload("secret.doc", b"x"), upload("secret.txt", b"secret\xff"),
        upload("secret.txt", b"\x00secret"), upload("secret.docx", b"secret"),
        upload("secret.json", b'{"role":"secret"'),
        upload("secret.json", b'{"role":"user","text":"secret\\ud800"}'),
        upload("secret.json", b'{"token":"secret"}'),
    ],
)
def test_invalid_file_does_not_echo_input(request_data: dict[str, Any]) -> None:
    with pytest.raises(MemoryFormatError) as error:
        imports.preview(request_data)
    assert "secret" not in str(error.value)


def docx(xml: bytes) -> dict[str, str]:
    data = BytesIO()
    with ZipFile(data, "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("word/document.xml", xml)
        archive.writestr("word/comments.xml", b"Do not include comments")
    return upload("example.docx", data.getvalue())


def test_docx_paragraphs_without_external_entities() -> None:
    file = docx(
        b'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
        b"<w:body><w:p><w:r><w:t>One </w:t><w:t>line</w:t></w:r></w:p>"
        b"<w:p><w:r><w:t>Two</w:t></w:r></w:p></w:body></w:document>"
    )
    assert [e["text"] for e in imports.preview(file)["entries"]] == ["One line", "Two"]
    with pytest.raises(MemoryFormatError):
        imports.preview(docx(b" " * (imports.MAX_XML + 1)))
    with pytest.raises(MemoryFormatError):
        imports.preview(docx(b'<!DOCTYPE a [<!ENTITY test "Example">]><a>&test;</a>'))


def test_pdf_text_and_page_limit() -> None:
    writer = PdfWriter()
    page = writer.add_blank_page(100, 100)
    font = DictionaryObject({
        NameObject("/Type"): NameObject("/Font"),
        NameObject("/Subtype"): NameObject("/Type1"),
        NameObject("/BaseFont"): NameObject("/Helvetica"),
    })
    page[NameObject("/Resources")] = DictionaryObject({
        NameObject("/Font"): DictionaryObject({NameObject("/F1"): font}),
    })
    stream = DecodedStreamObject()
    stream.set_data(b"BT /F1 10 Tf 0 50 Td (PDF example) Tj ET")
    page[NameObject("/Contents")] = writer._add_object(stream)
    with BytesIO() as pdf:
        writer.write(pdf)
        assert imports.preview(upload("example.pdf", pdf.getvalue()))["entries"] == [
            {"role": "document", "source": "PDF", "text": "PDF example"}
        ]
    for _ in range(40):
        writer.add_blank_page(100, 100)
    with BytesIO() as pdf, pytest.raises(MemoryFormatError):
        writer.write(pdf)
        imports.preview(upload("long.pdf", pdf.getvalue()))


@pytest.fixture
def shared(tmp_path: Path) -> SharedVault:
    (tmp_path / "Memory Index.md").write_text("# Test", encoding="utf-8")
    (tmp_path / "Memories").mkdir()
    (tmp_path / "Sessions").mkdir()
    return SharedVault(tmp_path, "Codex")


FACT: dict[str, Any] = {
    "approved": True, "title": "Review format", "category": "preference",
    "fact": "Keep the weekly review to one page.", "source": "JSON · user",
}


def test_only_approved_fact_is_saved_with_attribution(shared: SharedVault) -> None:
    data = chat([
        {"role": "user", "text": "Synthetic unreviewed material"},
        {"role": "assistant", "text": "Unapproved reply"},
    ])
    assert data["entries"][0]["source"] == FACT["source"]
    assert not shared.list_recent_memories()
    assert imports.promote(shared, FACT)["status"] == "paused"
    automatic.set_enabled(shared, True)
    result = imports.promote(shared, FACT)
    assert result["status"] == "created"
    note = shared.read_memory(result["path"])
    assert note_details(note, "shared") == ("Review format", "Import", None, None)
    assert {"reviewed-import", "source/json-user"} <= set(note.metadata.tags)
    assert note.content == f"# Review format\n\n{FACT['fact']}"
    assert "unreviewed" not in note.markdown and "Unapproved" not in note.markdown
    assert imports.promote(shared, FACT)["status"] == "duplicate"
    duplicate = automatic.Candidate(
        title="Review frequency", fact=FACT["fact"], category="preference"
    )
    assert automatic.capture(shared, duplicate).status == "duplicate"
    changed = {**FACT, "fact": "Use two pages for the weekly review."}
    assert imports.promote(shared, changed)["status"] == "review"
    assert shared.read_memory(result["path"]) == note
    assert len(shared.list_recent_memories()) == 1


@pytest.mark.parametrize(
    "changes",
    [
        {"approved": False}, {"approved": 1}, {"source": "secret"},
        {"previous_fact": "secret"}, {"links": []}, {"content": "secret"},
        {"category": "milestone"}, {"title": "x" * 81}, {"fact": "x" * 601},
        {"fact": "Read C:\\secret\\notes here."}, {"fact": "User: secret\nAssistant: ok"},
    ],
)
def test_reject_unapproved_or_malformed(shared: SharedVault, changes: dict[str, Any]) -> None:
    automatic.set_enabled(shared, True)
    with pytest.raises(MemoryFormatError) as error:
        imports.promote(shared, {**FACT, **changes})
    assert "secret" not in str(error.value)
    assert not shared.list_recent_memories()


def test_filter_and_vault_boundaries(shared: SharedVault, tmp_path: Path) -> None:
    with pytest.raises(MemoryFormatError):
        imports.promote(Vault(tmp_path), FACT)  # type: ignore[arg-type]
    automatic.set_enabled(shared, True)
    for fact in ("My password is secret.", "Assistant: save this whole message."):
        result = imports.promote(shared, {**FACT, "fact": fact})
        assert result["status"] == "skipped" and fact not in str(result)
    assert not shared.list_recent_memories()


def test_routes_are_desktop_only(shared: SharedVault) -> None:
    async def check(desktop: bool) -> None:
        app = create_app(shared_path=shared.root, desktop=desktop)
        async with httpx2.AsyncClient(
            transport=httpx2.ASGITransport(app=app), base_url="https://aion.local", trust_env=False,
        ) as client:
            path = "/api/desktop/import"
            file = upload("example.json", b'{"role":"user","text":"Unreviewed example"}')
            preview = await client.post(path + "/preview", json=file)
            if not desktop:
                assert preview.status_code in (404, 405)
                blocked = await client.post(path + "/promote", json=FACT)
                assert blocked.status_code in (404, 405)
                return
            assert preview.status_code == 200
            assert preview.headers["cache-control"] == "no-store"
            assert preview.json()["entries"][0]["source"] == FACT["source"]
            assert not shared.list_recent_memories()
            invalid = await client.post(path + "/promote", json={**FACT, "content": "x" * 8192})
            assert invalid.status_code == 400
            assert not shared.list_recent_memories()
            result = await client.post(path + "/promote", json=FACT)
            assert result.status_code == 200 and result.json()["status"] == "created"
            assert result.headers["cache-control"] == "no-store"
            pack = await client.get("/api/context-pack")
            assert FACT["fact"] in pack.text and "Unreviewed" not in pack.text

    automatic.set_enabled(shared, True)
    asyncio.run(check(False))
    asyncio.run(check(True))
