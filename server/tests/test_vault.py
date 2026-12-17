"""Integrity tests for the unmodified starter package."""

import json
import re
from pathlib import Path

from aion_memory.notes import FOLDERS, decode

VAULT = Path(__file__).resolve().parents[2] / "vault"
SYSTEM = VAULT / "00_System"


def test_seed_and_links() -> None:
    ids = set()
    for kind, name in FOLDERS.items():
        for file in (VAULT / name).glob("*.md"):
            note = decode(
                file.relative_to(VAULT).as_posix(), file.read_text(encoding="utf-8"), kind
            )
            assert note.metadata.id not in ids
            ids.add(note.metadata.id)
    assert len(ids) >= 3
    names = {p.stem for p in VAULT.rglob("*.md")}
    for file in VAULT.rglob("*.md"):
        text = file.read_text(encoding="utf-8")
        for target in re.findall(r"\[\[([^\[\]\n]+?)\]\]", text):
            name = target.split("|")[0].split("#")[0]
            if "/" in name:
                path = VAULT / name
                assert path.is_file() or path.with_suffix(".md").is_file()
            else:
                assert name in names


def test_dashboard_and_templates() -> None:
    for kind in FOLDERS:
        raw = (SYSTEM / "Templates" / f"{kind.title()}.md").read_text(encoding="utf-8")
        raw = raw.replace("{{date:YYYY-MM-DD}}", "2026-12-17").replace(
            "{{date:YYYYMMDD-HHmmss-SSS}}", "20261217-110003-019"
        )
        sample = decode("Example.md", raw.replace("{{title}}", "Example"), kind)
        assert sample.metadata.type == kind
    dashboard = (SYSTEM / "Dashboard.md").read_text(encoding="utf-8")
    shared_blocks = [
        b.strip() for b in re.findall(r"\x60\x60\x60aion-shared\n(.*?)\x60\x60\x60", dashboard, re.S)
    ]
    assert shared_blocks == ["recent", "priority", "entities"]
    plugins = json.loads((VAULT / ".obsidian/community-plugins.json").read_text(encoding="utf-8"))
    assert "aion-shared" in plugins
    plugin_main = VAULT / ".obsidian/plugins/aion-shared/main.js"
    assert plugin_main.is_file()
    assert "PluginSettingTab" in plugin_main.read_text(encoding="utf-8")

    example_dashboard = (SYSTEM / "Examples/Example Dashboard.md").read_text(encoding="utf-8")
    queries = re.findall(r"\x60\x60\x60dataview\n(.*?)\x60\x60\x60", example_dashboard, re.S)
    assert len(queries) == 3
    assert all(name in queries[0] for name in FOLDERS.values())
    assert "LIMIT 10" in queries[0] and "file.mtime DESC" in queries[0]
    assert 'importance = "high"' in queries[1]
    assert '"#active"' in queries[2] and "GROUP BY" in queries[2]


def test_dashboard_navigation_and_style() -> None:
    dashboard = (SYSTEM / "Dashboard.md").read_text(encoding="utf-8")
    shortcuts = dashboard.split("[!aion-cortex]", 1)[1].split("## Recent memories", 1)[0]
    assert "![[00_System/Aion cortex.png|" in shortcuts
    targets = re.findall(r"(?<!!)\[\[([^|\]]+)", shortcuts)
    assert set(targets) == {
        "00_System/Views/Core Memory",
        "00_System/Views/Active Projects",
        "00_System/Views/Recent Logs",
        "00_System/Memory_Desktop.canvas",
    }
    config = VAULT / ".obsidian"
    appearance = json.loads((config / "appearance.json").read_text(encoding="utf-8"))
    assert "aion-desktop" in appearance["enabledCssSnippets"]
    assert (config / "snippets/aion-desktop.css").is_file()


def test_dashboard_motion_controls() -> None:
    dashboard = (SYSTEM / "Dashboard.md").read_text(encoding="utf-8")
    cortex = dashboard.split("[!aion-cortex]", 1)[1].split("## Recent memories", 1)[0]
    assert 'type="checkbox" aria-label="Pause animation"' in cortex
    css = (VAULT / ".obsidian/snippets/aion-desktop.css").read_text(encoding="utf-8")
    motion = css.split("@media (prefers-reduced-motion: no-preference)", 1)[1]
    assert ".aion-pause input:checked" in motion and "animation-play-state: paused" in motion
    for name in ("synapses", "signal"):
        assert f"animation: aion-{name} " in motion
        assert f"@keyframes aion-{name} " in css


def _check_canvas(canvas_path: Path, expected_block: str) -> None:
    canvas = json.loads(canvas_path.read_text(encoding="utf-8"))
    ids = {n["id"] for n in canvas["nodes"]}
    assert len(ids) == len(canvas["nodes"])
    cards = set()
    for i, node in enumerate(canvas["nodes"]):
        assert node["type"] in ("file", "text")
        assert node["width"] > 0 and node["height"] > 0
        for other in canvas["nodes"][:i]:
            assert any(
                node[axis] + node[size] <= other[axis] or other[axis] + other[size] <= node[axis]
                for axis, size in [("x", "width"), ("y", "height")]
            )
        if node["type"] == "file":
            file = VAULT / node["file"]
            assert expected_block in file.read_text(encoding="utf-8")
            cards.add(file.stem)
    assert cards == {"Core Memory", "Recent Logs", "Active Projects"}
    for edge in canvas["edges"]:
        assert edge["fromNode"] in ids and edge["toNode"] in ids
        assert edge["id"] not in ids
        ids.add(edge["id"])


def test_canvas_references_and_geometry() -> None:
    _check_canvas(SYSTEM / "Memory_Desktop.canvas", "\x60\x60\x60aion-shared")
    _check_canvas(SYSTEM / "Examples/Example Memory_Desktop.canvas", "\x60\x60\x60dataview")
