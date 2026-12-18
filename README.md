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
  - Exposes four basic MCP tools and shared-vault Smart Auto-Memory over stdio for desktop and CLI AI clients.
  - Supports both standalone mode (`01_Core_Memory/`, `02_Episodic_Logs/`, `03_Entities/`) and shared multi-assistant `AI Memory` mode (`Memories/`, `Sessions/`, `Memory Index.md`).
- **Obsidian Integration (`vault/`)**
  - Styled [Dashboard](vault/00_System/Dashboard.md), [Memory Desktop Canvas](vault/00_System/Memory_Desktop.canvas), [vault guide](vault/00_System/Guide.md), CSS snippet ([aion-desktop.css](vault/.obsidian/snippets/aion-desktop.css)), and bundled [aion-shared](vault/.obsidian/plugins/aion-shared/main.js) community plugin.

## Quick Start

### Windows desktop app

Run **Aion-Setup.exe** to install Aion for your Windows account. Launch it from the Desktop or Start menu. If prompted, choose the **AI Memory** folder containing `Memory Index.md`, `Memories` and `Sessions`, or select an existing starter vault. Keep your Markdown files in their original location.

The Windows x64 app uses Microsoft Edge WebView2 and .NET Framework 4.8. It includes the dashboard, fonts and a private Python runtime. The app talks to its backend through process pipes. You can close and reopen Aion without opening a terminal, starting the web server or using port 8787. Opening the shortcut again brings the existing window forward.

- The installed app lives in `%LOCALAPPDATA%\Programs\Aion`. Its WebView2 profile and vault selection live separately in `%LOCALAPPDATA%\Aion`.
- To select another location, close Aion and run `& "$env:LOCALAPPDATA\Programs\Aion\Aion.exe" --choose-vault` in PowerShell. To open a vault once, pass `--vault "C:\Path\To\AI Memory"`. This takes priority over `OBSIDIAN_VAULT_PATH` and the saved selection.
- For a portable copy, extract **Aion-Windows-x64.zip** into its own folder and run **Aion.exe**. Keep the adjacent files and directories together.
- To update, close Aion and rerun the installer. To remove the app, close Aion, remove its shortcuts and delete the installed program folder. Check whether your MCP client uses that folder's Python runtime before removing it. Keep the vault itself.

### Build and test the Windows app

From the repository root on Windows, use a 64-bit Python 3.13 environment configured as in step 1 below and Node.js 20 or later. The build fetches the pinned WebView2 SDK, Python embeddable runtime and Python packages. It uses the .NET Framework compiler included with Windows.

```powershell
.\.venv\Scripts\python.exe .\desktop\build.py
.\dist\Aion-Setup.exe
# After installation, test with a disposable vault.
.\.venv\Scripts\python.exe .\desktop\verify.py
```

The two release files go in `dist/`. The package includes no user vault or saved vault paths. It is unsigned.

### Prerequisites for running from source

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

### Smart Auto-Memory

In a shared vault, turn on **Settings → Smart Auto-Memory**. The switch applies to the shared folder and all its connected assistants. It defaults to off for new vaults. Pausing preserves existing notes and manual saves. The only setting stored in `.aion-auto-memory` is on or off. The desktop window can be closed during capture.

The assistant identifies meaningful information in the current conversation. Aion checks that single proposed fact, adds metadata and links, and verifies the written Markdown. Aion does not monitor other apps, read chat logs or call a separate model. This requires a connected MCP client that follows the capture instruction. Start a fresh conversation or reconnect the local MCP server after updating. A client may ask for permission to use a write tool.

Use the following rule in the assistant's local Aion instructions alongside your existing vault and privacy rules.

> Before finishing substantive work or responding to a confirmed preference, consider the current turn for Smart Auto-Memory. Skip routine chat, guesses, temporary requests, sensitive or private content, raw messages and opt-outs. Start with the shared index and search existing notes by topic. Automatically call `capture_memory` for each new durable fact or a single meaningful milestone. Use a stable topic and one short fact. Include the project when applicable. Read any match before correcting it. Never bypass paused or skipped results. Keep explicit user-requested saves separate.

A typical `capture_memory` call uses one structured argument.

```json
{
  "memory": {
    "category": "preference",
    "title": "Release notes",
    "fact": "Use short bullet lists in release notes.",
    "project": "Atlas"
  }
}
```

- Categories include `preference`, `setup`, `decision`, `lesson`, `correction`, `project` and `milestone`. Projects require a project name. Milestones go in Sessions and require `project`, `decision` and `next_step`. Use `open_questions` if needed. Avoid repeating a milestone as a separate fact.
- In **Memories**, filter by the `auto-memory` tag. A single matching project entity is linked automatically. Supply exact existing memory or session paths in `links` for other related notes.
- Only `created` or `updated` indicates a write. Repeated text in the same project returns `duplicate`. A topic conflict or similar wording may return `review`. After reading a matching automatic fact, use the same title, category and project with its exact `previous_fact` to correct it. Manual notes and handoffs are protected from automatic replacement.
- `paused` and `skipped` never store the candidate. The local checks catch common secrets, contact details, transcript markers and casual phrases. Assistants still need to omit sensitive information and recognize paraphrases.

### Automatic output tracking

With Smart Auto-Memory enabled, Codex, Claude Code and Antigravity can report completed work in one searchable session note. Start a fresh session after updating the MCP server. Add this rule alongside the Smart Auto-Memory instructions in each assistant's local rules.

> Automatic output tracking for completed project work. Before the final reply, include the results in one capture_memory milestone without a reminder. Use a short distinct task title, project, fact summarizing the verified output, decision, next_step and any open_questions. Add outputs = {files, artifacts, checks, revision} when available. Use arrays of changed project-relative paths and generated artifact paths with forward slashes (40 total), up to 12 brief check results including failures or tests not run, and a verified 7-12 character Git revision only if it contains this work. Omit absent fields. Never include private material, absolute paths, raw logs, transcripts, credentials or file contents. Respect opt-outs, pause, search, verification and duplicate rules above. If the tool lacks outputs, summarize safe results in the same milestone fact. When resuming, search_memories by project with tag="outputs", read the matching handoff and verify current files before relying on it.

Example argument for `capture_memory`

```json
{
  "memory": {
    "category": "milestone",
    "project": "Atlas",
    "title": "Calendar PDF export",
    "fact": "The calendar now exports a printable weekly schedule.",
    "decision": "Generate the PDF locally.",
    "next_step": "Check the printed margins.",
    "outputs": {
      "files": ["src/calendar.py", "tests/test_calendar.py"],
      "artifacts": ["dist/week.pdf"],
      "checks": ["Export tests passed", "Print preview not tested"],
      "revision": "abc1234"
    }
  }
}
```

Search with `search_memories(query="Atlas", tag="outputs")` and pass the matching path to `read_memory`. The note also appears in Aion as a single session. Tracking relies on the assistant calling the tool at completion. Interrupted sessions can miss a handoff. References point to the author's project and may become stale. Aion does not open, upload or copy the referenced files. Other assistants need access to the project to inspect them. Pausing Smart Auto-Memory stops new captures.

### Gemini Desktop and ChatGPT Desktop

In the Windows app select **Connect → Assistants**, then choose **Gemini** or **ChatGPT**. The client-specific **Copy instructions** button copies a formatting prompt without any of your notes. **Copy context** is separate and includes vault data.

- **ChatGPT Desktop with local tools.** The [ChatGPT desktop app and Codex share MCP configuration](https://learn.chatgpt.com/docs/extend/mcp) on the same host. Keep the existing Aion server. In a local Work session that can call it, use `capture_memory` with `client: "ChatGPT"` alongside `memory` for attribution. Codex sessions leave `client` out. Restart the connection or start a new local session after updating the server. Tool access varies by mode.
- **Gemini Desktop and other chats without local MCP.** Paste the instructions into a new chat. When the assistant proposes a fact, review the JSON block and copy it. Press **Ctrl+V** on **Home** or **Connect** in the Aion Windows app to save the fact. The app accepts a single marked block, including a JSON code fence, while the shared vault and Smart Auto-Memory are enabled. Aion never reads desktop chat histories or watches the clipboard. The [Gemini connected app setup](https://support.google.com/gemini/answer/17209137?hl=en) is separate and uses a server URL.

A proposed fact from a desktop conversation looks like this.

```json
{"aion":"Gemini","category":"decision","project":"Atlas","title":"Time display","fact":"Show launch times in UTC."}
```

The first field must be `aion`, with value `Gemini` or `ChatGPT`. The label comes from the block. Aion validates the fact, detects duplicates and links a matching project automatically. Desktop paste cannot overwrite a note, supply links, or write to the starter vault. The handoff endpoint exists only inside the packaged desktop worker.

### MCP Tools

| Tool | Inputs | Purpose |
| --- | --- | --- |
| `save_memory` | `title`, `content`, `type`, `importance`, `tags`, `links`, optional `project` | Create or replace a note (`core`, `episodic`, `entity`) |
| `capture_memory` | `memory` with `title`, `category`, `fact` and optional context, optional `client` for ChatGPT Work | Check and save an assistant-selected fact in a shared vault |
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
