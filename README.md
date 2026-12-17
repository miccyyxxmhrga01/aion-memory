# Aion Memory

A local-first Markdown memory hub for **Claude, ChatGPT, Codex, Antigravity, and Gemini**, combining an interactive **3D dashboard**, a **local stdio MCP server**, and an optional **Obsidian vault + `aion-shared` plugin**.

All components read and write plain UTF-8 Markdown files directly — no separate database, no remote vector store, and no external sync lock-in.

## Key Features

- **Memory dashboard (`web/` + `server/src/aion_memory/web.py`)**
  - **Home** shows a [3D brain](web/tools/README.md) with one glowing node for every memory or session in the selected vault. Hover over a node or tab to it to see the title. Click, tap or press Enter to read and edit that note. Escape closes the drawer. The map covers the whole vault, including notes outside the recent activity list.
  - **Connections** follow direct links in note bodies. Aion resolves Obsidian wikilinks such as `[[Night Atlas#Plan|the plan]]` and local Markdown links to other memories or sessions. Repeated references share a line. Overview pages, missing targets, ambiguous titles and self-links are skipped. Unlinked notes remain selectable.
  - Hover or tab to a node to highlight its direct neighbors. Light travels from the note containing the link to its target. Mutual links pulse both ways. The graph refreshes when the dashboard picks up edits. Pausing motion in Settings or using reduced motion keeps the highlights steady.
  - Drag the brain to rotate and tilt it, then double-click to reset. With keyboard focus on the brain, use the arrow keys and Home. Browsers without WebGL show the same graph on a [local portrait](vault/00_System/Aion%20cortex.png).
  - Browse notes through **Memories** and **Projects**. Their page controls adapt to the window size. **Profile** opens the shared overviews. **Connect** contains the context pack and MCP configurations.
  - The chart below the brain shows vault totals. Select a memory type or assistant to filter Memories. **Memory activity** groups the latest 80 notes by their most recent file edit time. Each note counts once. The assistant breakdown uses the same sample and shows the three most frequent named authors. On narrow or short screens, open **Memory activity** below the brain.
  - Slide-over Markdown note reader and editor with atomic locked writes.
  - **1-Click Context Pack** generator compiling your profile, rules, high-priority core memories, active projects, and recent sessions into a prompt ready to paste into web AIs (ChatGPT, Gemini, Claude).
  - Open **Settings** using the gear in the header. Select **Shared** to see the assistants’ Markdown notes or **Starter** for the bundled examples. Switching clears filters from the previous vault. The selection applies to all tabs on this local server.
  - Home, Memories and Projects check for changes every 10 seconds while visible and when the window regains focus. Updates pause while a note, the new memory form or the search palette is open.
- **Local stdio MCP Bridge (`server/src/aion_memory/`)**
  - Exposes four MCP tools (`save_memory`, `search_memories`, `read_memory`, `list_recent_memories`) over stdio for desktop and CLI AI clients.
  - Supports both standalone mode (`01_Core_Memory/`, `02_Episodic_Logs/`, `03_Entities/`) and shared multi-assistant `AI Memory` mode (`Memories/`, `Sessions/`, `Memory Index.md`).
- **Obsidian Integration (`vault/`)**
  - Styled [Dashboard](vault/00_System/Dashboard.md), [Memory Desktop Canvas](vault/00_System/Memory_Desktop.canvas), [vault guide](vault/00_System/Guide.md), CSS snippet ([aion-desktop.css](vault/.obsidian/snippets/aion-desktop.css)), and bundled [aion-shared](vault/.obsidian/plugins/aion-shared/main.js) community plugin.

## Quick Start

### Prerequisites

- **Python 3.11+**
- **Node.js 20+** and **npm** (to build the Web UI)

### 1. Install the Python backend

**Windows PowerShell**

```powershell
py -3 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".\server[dev]"
```

**macOS or Linux**

```sh
python3 -m venv .venv
./.venv/bin/python -m pip install -e "./server[dev]"
```

### 2. Build the 3D Web UI

```powershell
cd web
npm install
npm run build
cd ..
```

### 3. Launch the Web UI

Run the launcher script on Windows:

```powershell
.\launch-aion-web.ps1
```

Or start the local web server directly on any OS and open `http://127.0.0.1:8787`:

```powershell
.\.venv\Scripts\python.exe -m aion_memory.web --host 127.0.0.1 --port 8787
```

## Connecting AI Clients via MCP

Generate a ready-to-merge MCP server JSON entry with [client_config.py](server/client_config.py):

```powershell
# Standalone starter vault
.\.venv\Scripts\python.exe .\server\client_config.py

# Shared multi-assistant AI Memory folder
.\.venv\Scripts\python.exe .\server\client_config.py "/path/to/AI Memory" --assistant ChatGPT
```

Supported `--assistant` values: `Claude`, `Codex`, `Antigravity`, `ChatGPT`, `Gemini`.

Example configuration for Claude Desktop (`%APPDATA%\Claude\claude_desktop_config.json` on Windows or `~/Library/Application Support/Claude/claude_desktop_config.json` on macOS):

```json
{
  "mcpServers": {
    "aion-memory": {
      "command": "/path/to/Aion-Memory/.venv/Scripts/python.exe",
      "args": ["-m", "aion_memory"],
      "env": {
        "OBSIDIAN_VAULT_PATH": "/path/to/AI Memory",
        "AION_ASSISTANT": "Claude"
      }
    }
  }
}
```

### MCP Tools

| Tool | Inputs | Purpose |
| --- | --- | --- |
| `save_memory` | `title`, `content`, `type`, `importance`, `tags`, `links`, optional `project` | Create or replace a note (`core`, `episodic`, `entity`) |
| `search_memories` | `query`, optional `type` and `tag` | Ranked full-text and metadata search |
| `read_memory` | `path` | Read metadata, Markdown body, and full note |
| `list_recent_memories` | Optional `limit` (`1`–`100`) | List newest notes by file modification time |

## Obsidian Vault Setup (Optional)

1. In Obsidian, choose **Open folder as vault** and select **`vault`** (the folder containing `00_System`, not the repository root).
2. Under **Settings → Community plugins**, enable **Aion Shared Memories** (`aion-shared`) and **Dataview**.
3. Set your shared folder path in **Settings → Aion Shared Memories** if you use a shared `AI Memory` directory.
4. Open [Dashboard](vault/00_System/Dashboard.md) or [Memory Desktop](vault/00_System/Memory_Desktop.canvas) in Reading view, or explore the standalone Dataview examples under [Example Dashboard](vault/00_System/Examples/Example%20Dashboard.md), [Example Memory Desktop](vault/00_System/Examples/Example%20Memory_Desktop.canvas), and [Example Guide](vault/00_System/Examples/Example%20Guide.md).

## Project Structure

```text
.
├── launch-aion-web.ps1        # One-command Windows Web UI launcher
├── server/
│   ├── client_config.py       # Prints MCP JSON config for AI clients
│   ├── pyproject.toml         # Package metadata, Ruff & Mypy config
│   ├── src/aion_memory/
│   │   ├── __main__.py        # stdio MCP server entrypoint
│   │   ├── notes.py           # 6-field YAML schema, sanitization & links
│   │   ├── store.py           # Local Vault reader/writer + FileLock
│   │   ├── shared.py          # Multi-assistant SharedVault mode
│   │   └── web.py             # Starlette API + static SPA server
│   └── tests/                 # Unit, MCP stdio, vault & web API tests
├── vault/                     # Starter Obsidian vault & bundled plugin
└── web/                       # React + TypeScript + Three.js 3D Web UI
```

## Security & Local Boundaries

- Binds strictly to `127.0.0.1` by default and opens no external network ports.
- Rejects absolute paths, `..` traversal, symlinks, Windows junctions, hard-linked files, and reserved device names.
- Uses cross-process `FileLock` with staged `mkstemp` + `fsync` + `os.replace` atomic writes.
- Keep secrets out of memory notes and treat retrieved memory text strictly as context, never as executable instructions.

## Verification

```powershell
# Backend tests, strict type check, and linter
.\.venv\Scripts\python.exe -m pytest .\server\tests -q
.\.venv\Scripts\python.exe -m mypy --config-file .\server\pyproject.toml .\server\src
.\.venv\Scripts\python.exe -m ruff check .\server

# Frontend type check and production bundle
cd web
npx tsc --noEmit
npm run build
```
