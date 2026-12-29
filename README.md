<div align="center">

<img src="docs/aion-native.svg" width="88" height="88" alt="Aion Memory Logo" />

# Aion Memory

**Share Markdown notes across AI assistants and explore their connections in 3D.**

[**Download Aion Native for Windows x64 (MSI)**](https://github.com/miccyyxxmhrga01/aion-memory/releases/download/native-v0.2.0/Aion-Native-0.2.0-x64.msi)

[Release notes for v0.2.0](https://github.com/miccyyxxmhrga01/aion-memory/releases/tag/native-v0.2.0) · [SHA-256 checksum](https://github.com/miccyyxxmhrga01/aion-memory/releases/download/native-v0.2.0/Aion-Native-0.2.0-x64.msi.sha256)

[![Rust](https://img.shields.io/badge/Rust-eframe%20%2B%20wgpu-38bdf8?style=flat-square&labelColor=0f172a)](rust/aion-native/Cargo.toml)
[![MCP](https://img.shields.io/badge/MCP-stdio-a855f7?style=flat-square&labelColor=0f172a)](rust/aion-core/src/mcp.rs)
[![license](https://img.shields.io/badge/license-MIT-22c55e?style=flat-square&labelColor=0f172a)](LICENSE)
[![security](https://img.shields.io/badge/Security-127.0.0.1%20Local--Only-1d4ed8?style=flat-square&labelColor=0f172a)](#security--local-boundaries)

[Quick Start](#quick-start) · [Build Aion Native](#build-aion-native) · [Features](#features) · [Search](#local-discovery) · [Project files](#project-files) · [MCP tools](#mcp-tools) · [Auto-memory](#smart-auto-memory--output-tracking) · [Agent projects](#background-agent-projects-windows) · [Obsidian](#obsidian-vault-setup-optional) · [Verification](#verification)

</div>

---

**Aion Memory** lets Claude, ChatGPT, Codex, Antigravity and Gemini share project decisions, preferences and session handoffs through the Model Context Protocol (MCP). Your notes live in local UTF-8 Markdown files that you can open in Obsidian or any text editor.

**Aion Native** renders the brain, spine and branching nerves in 3D with Rust and wgpu. Hover over a memory to see its connections light up along the nerve fibers. Home shows memory counts, activity and assistant contributions directly on the star field. Open **Memories** to browse notes or **Projects** to pick up a handoff.

![Aion Native dashboard showing the 3D memory map, recent notes, top projects, assistant contributions and weekly activity](docs/aion-native-dashboard.jpg)

*Aion Native 0.2.0 on Windows with 124 sample memories.*

Open [**Context Lens**](docs/context-lens.md) to choose a project and explore its memories in **Galaxies** or **Brain**. Select a star to see its source and linked notes. Search, filter by domain or omit individual results, then choose **Review context** to see exactly what will be copied.

![Aion Native Context Lens showing color-coded domains and linked notes in a sample project](docs/aion-native-galaxies.jpg)

*The sample vault uses explicit domain tags. Your map reflects the tags and links in your own notes.*

## Quick Start

### Aion Native for Windows x64

1. [Download the Windows installer](https://github.com/miccyyxxmhrga01/aion-memory/releases/download/native-v0.2.0/Aion-Native-0.2.0-x64.msi) and run it. This release is unsigned, so Windows may show an unknown publisher warning.
2. Open **Aion Native** from the Start menu. The MSI installs for your Windows account and includes the native app and MCP server. You can keep the earlier WebView2 app installed alongside it.
3. Aion looks for your configured vault first. If you’re starting fresh, the Start menu shortcut opens an empty vault in `%LOCALAPPDATA%\Programs\Aion Native\vault`. Select **+ New memory** and save a note to see it on the map.

After upgrading, reconnect any running MCP clients to load the new server. The [Context Lens guide](docs/context-lens.md) explains project-scoped retrieval and when tools can still access the full vault.

To switch vaults, run this in PowerShell and select the folder containing `Memory Index.md`, `Memories` and `Sessions`, or choose a [starter vault](vault/).

```powershell
& "$env:LOCALAPPDATA\Programs\Aion Native\aion-native.exe" --choose-vault
```

To remove the app, uninstall **Aion Native** in Windows Settings under **Apps**. Your notes stay on disk.

### Build Aion Native

For development, use the Windows x64 MSVC Rust toolchain and Visual Studio C++ Build Tools. From the repository root, run these commands in PowerShell.

```powershell
cargo test --manifest-path rust/Cargo.toml --workspace --release --locked
cargo run --manifest-path rust/Cargo.toml --release --locked -p aion-native -- --vault .\vault
```

To build the MSI and its checksum, pass the folder containing WiX 3.14.1’s `candle.exe` and `light.exe` to the [packaging script](rust/windows/build.ps1). It writes both files to `rust\target\installer`.

```powershell
.\rust\windows\build.ps1 -WixBin "C:\Path\To\WiX\bin"
```

## Web dashboard and WebView2 desktop app

The following setup instructions and dashboard preview cover the Python and React edition. For the Rust app, use the [native quick start](#quick-start).

![Web dashboard showing the 3D memory map](docs/aion-threads.png)

### Windows desktop app

Run **Aion-Setup.exe** to install Aion for your Windows account. If you cloned this repository, [build the installer](#build-and-verify-the-windows-app) or [run from source](#run-from-source).

Launch Aion from the Desktop or Start menu. If prompted, choose the **AI Memory** folder containing `Memory Index.md`, `Memories` and `Sessions`, or select the [starter vault](vault/). To try search by meaning, [install the optional local model](#local-discovery).

The Windows x64 app uses Microsoft Edge WebView2 and .NET Framework 4.8. It includes the dashboard, fonts and a private Python runtime. The app talks to its backend through process pipes. You can close and reopen Aion without opening a terminal, starting the web server or using port 8787. Opening the shortcut again brings the existing window forward, and launching Aion Desktop starts one independent background queue runner for **Projects**.

- The installed app lives in `%LOCALAPPDATA%\Programs\Aion`. Its WebView2 profile and vault selection live separately in `%LOCALAPPDATA%\Aion`.
- To select another location, close Aion and run `& "$env:LOCALAPPDATA\Programs\Aion\Aion.exe" --choose-vault` in PowerShell. To open a vault once, pass `--vault "C:\Path\To\AI Memory"`. This takes priority over `OBSIDIAN_VAULT_PATH` and the saved selection.
- For a portable copy, extract **Aion-Windows-x64.zip** into its own folder and run **Aion.exe**. Keep the adjacent files and directories together.
- To update, close Aion and rerun the installer. If a background worker is still using the embedded runtime, Setup prompts you to wait for jobs to finish (or sign out and back in) before installing. To remove the app, close Aion, remove its shortcuts and delete the installed program folder. Check whether your MCP client uses that folder's Python runtime before removing it. Keep the vault itself.

### Run from source

Use Python 3.11 or later and Node.js 20 or later with npm. Run the commands from the repository root.

**1. Install the Python backend**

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

**2. Build the 3D Web UI**

```powershell
cd web
npm ci
npm run build
cd ..
```

**3. Launch the Web UI**

On Windows, run the launcher script.

```powershell
.\launch-aion-web.ps1
```

To try the included starter vault, start the server directly and open [the dashboard](http://127.0.0.1:8787). Replace the vault path with your own folder when you are ready.

**Windows PowerShell**

```powershell
.\.venv\Scripts\python.exe -m aion_memory.web --vault .\vault
```

**macOS or Linux**

```sh
./.venv/bin/python -m aion_memory.web --vault ./vault
```

### Build and verify the Windows app

From the repository root on Windows, use a 64-bit Python 3.13 environment configured as in step 1 above and Node.js 20 or later. The build fetches the pinned WebView2 SDK, Python embeddable runtime and Python packages. It uses the .NET Framework compiler included with Windows.

```powershell
.\.venv\Scripts\python.exe .\desktop\build.py
.\dist\Aion-Setup.exe
# After installation, test with a disposable vault.
.\.venv\Scripts\python.exe .\desktop\verify.py
```

The two release files go in `dist/`. The package includes no user vault or saved vault paths. It is unsigned.

---

## Features

These controls and background services describe the web dashboard and WebView2 app. See [Aion Native](#quick-start) for the Windows MSI.

- **Floating threads.** Pull a dot to move the entire network. The nearest threads follow first, then the rest catch up and settle on release. Drag the background to rotate at normal zoom, or to pan after zooming in. Pause floating motion in **Tools → Settings** or use the operating system’s reduced motion preference.
- **Interactive 3D memory map.** A new memory lights up an existing thread and adds a selectable dot inside the brain or on the spinal cord or nerves. Nerve fibers remain visible even in an empty vault. Archived documents and conversations use diamond markers on nerve branches. Open a marker to read its source. The arrow keys turn the model. Double-click the background or press Home to reset.
- **Memory links and search.** Connections follow direct links in note bodies, including Obsidian wikilinks such as `[[Night Atlas#Plan|the plan]]` and local Markdown links. Hover or tab to a node to highlight direct neighbors. The pulse travels out along the source fiber and in along the target fiber. Aion skips repeated references, overview pages, missing targets, ambiguous titles, and self-links. Jump straight to any search result with **Show on map** (`Shift+Enter`).
- **Home.** The bottom dashboard shows note totals, recent activity and authors. On shorter or narrower windows, counts move beside the map or stack above the controls. Choose **Ask Aion**, **+** for a new note or the four-square **Tools** button for the other views and settings. Choose the vault, interface theme, brain palette and motion in Settings. Home, Memories and Projects refresh on focus and every ten seconds when visible and idle.
- **[Ask Aion](docs/discovery.md)** shows cited passages, timelines, topic waves, charts and project insights. Select **Include archived sources** to rank messages and file passages alongside notes. Ask “When did I first mention Atlas?” to see the earliest dated match. Open a result at its original line.
- **Group related notes** on the brain brings similar memories together on existing threads. Hover or focus a node to highlight the group. Switch grouping off to restore the original positions.
- **[Organize](docs/organize.md)** maintains cited summaries in `Aion Projects/` and builds topic hubs. Open **Evidence** to review new memory suggestions and compare proposed updates with the existing text. Review tag accuracy under **Review → Tag runs**, or save, merge and restore virtual folders under **Folders → Layouts & merge**.
- **[Sources](docs/sources.md)** searches imported conversations, files, Git history and online documents. Folder checks and live capture require setup. Sources stay separate from shared notes.
- **1-Click Context Pack:** **Connect** compiles your profile, rules, high-priority core memories, active projects, and recent sessions into a ready-to-paste prompt for web AIs (ChatGPT, Gemini, Claude).
- **WebView2 desktop app and background runner.** Single-instance WebView2 + .NET Framework 4.8 desktop shell featuring the orbital **A** logo (`aion.svg` / `Aion.ico`) across the toolbar, loading screen, favicon, and Windows icon. Launching Aion Desktop automatically starts one independent queue runner from the bundled runtime.
- **Local stdio MCP Bridge:** Exposes memory, Smart Auto-Memory, single-task delegation, and background team project tools over stdio in both standalone mode (`01_Core_Memory/`, `02_Episodic_Logs/`, `03_Entities/`) and shared multi-assistant `AI Memory` mode (`Memories/`, `Sessions/`, `Memory Index.md`).
- **Optional Obsidian Integration:** Styled [Dashboard](vault/00_System/Dashboard.md), [Memory Desktop Canvas](vault/00_System/Memory_Desktop.canvas), [vault guide](vault/00_System/Guide.md), CSS snippet ([aion-desktop.css](vault/.obsidian/snippets/aion-desktop.css)), and bundled [aion-shared](vault/.obsidian/plugins/aion-shared/main.js) community plugin.

---

## Background Agent Projects (Windows)

Open Aion Desktop to start the local queue runner. Open **Projects**, choose **New run**, enter a new folder name and describe the goal and acceptance criteria. The runner needs Git, both signed-in CLIs described below and an awake machine. It continues after the desktop window, chat or browser closes. Windows sign-in and the optional web launcher do not start it. After reboot, open Aion Desktop and resume any interrupted runs.

In a fresh shared Codex or Antigravity MCP connection, use `start_team_project` with a request like this:

```json
{
  "request": {
    "project": "ExampleSplitter",
    "objective": "Build a small equal-expense splitter with two CommonJS modules, tests and a README.",
    "max_calls": 12,
    "max_repairs": 1
  }
}
```

- **Queue Controls & Shutdown:** `team_projects` lists recent runs. `control_team_project` takes a run ID as `key` and an `action` of `pause`, `resume` or `stop`. Pause waits for the current batch. Stop cancels pending local work. Calls already sent may count. Run the independent runner first when a client kills child processes on exit. To stop the runner after work ends, create an empty file named `shutdown` in `%LOCALAPPDATA%\Aion\teams`. It removes the signal when it exits.
- **Existing Project Inputs:** Add `inputs` to the MCP request with up to 12 explicitly selected relative paths under `AION_WORKSPACE`. Aion copies these into a new Git project. Original files stay untouched. Both providers receive the objective, selected contents, generated code and reviews. Keep secrets out. The private local queue, snapshots and worktrees remain under `%LOCALAPPDATA%\Aion\teams\<id>`.
- **Plan, Build, Review & Repair Loop:** Codex plans a contract. Both agents build in separate worktrees with disjoint file assignments, then review each other. Aion retries invalid responses once and returns failed checks or review feedback to both agents for repairs. The cap counts every attempted model call, including retries. Optional `budget_cents` and `reserve_cents` cap the sum of user-estimated per-call reserves. Aion cannot measure or guarantee a provider's actual bill.
- **Limits & Automated Checks:** A plan can assign up to 12 files. Each file is limited to 48 KiB and the combined project to 96 KB. Automated checks parse Python and JSON and run synchronous CommonJS `*.test.js` in QuickJS with memory and time limits. Use global `assert(condition, label)` and project-root relative `require`. No Node APIs or shell scripts run. Other formats receive file validation and peer review only. Inspect the checks and review the diff before use.
- **Output & Checkpoint Recovery:** Passing projects appear at `%USERPROFILE%\Aion-Work\<project>` by default. Aion refuses to replace an existing folder. Use `git tag` in the result to see checkpoints and `git switch -c recovered <tag>` to revisit one. Failed runs retain their private Git history in the job's `repo` folder. Use `git worktree add --detach <new-folder> <checkpoint>` there to recover a snapshot without overwriting files.

---

## Delegate a Single Task (Windows)

Connect both clients to the shared Aion server with their respective `AION_ASSISTANT` values and reconnect after updates. Allow 120 seconds per call. The signed-in [Antigravity CLI](https://antigravity.google/docs/getting-started/) must be at `%LOCALAPPDATA%\agy\bin\agy.exe`. Aion uses the newest installed `%LOCALAPPDATA%\OpenAI\Codex\bin\*\codex.exe` or the absolute executable path in `AION_CODEX_EXE`. Check authentication with `agy login` and `codex login status`.

1. In Codex, ask Aion to call `ask_antigravity` with `file="example.py"` and `task="Create a total(values) function that returns sum(values)."`
2. In Antigravity, ask Aion to call `ask_codex` with the same file and `task="Keep total and add double_total(values) using total."`
3. Check `%USERPROFILE%\Aion-Work\example.py`. Each response includes a summary, conversation ID and the action taken. Omit `file` for a text-only answer.

- **Scoped Headless Approval:** The calling client may ask permission to start a job. For a preauthorized headless run, scope approval to the outgoing tool for that invocation. Codex accepts `-c 'mcp_servers.aion.tools.ask_antigravity.approval_mode="approve"'` and Antigravity accepts `--settings '{"permissions":{"allow":["mcp(aion/ask_codex)"]}}'`. These options apply to all calls to that tool during the run. Use a dedicated workspace and a trusted task. No global approval change is needed.
- **Workspace & File Guardrails:** By default both clients share `%USERPROFILE%\Aion-Work`. For a project, set `AION_WORKSPACE` in both Aion server environments to the same existing absolute project directory and reconnect. Use a narrow project folder under version control. Each call can create or replace one supported UTF-8 source or text file up to 48 KiB. Use forward slashes and existing parent folders. Hidden paths, links, memory files, blank replacements and stale edits are rejected.
- **Authorization & Safety:** Only delegate explicitly authorized content. The task and selected file go to the target provider and may consume account quota. Never select secrets. The worker runs in a temporary folder and proposes complete file content. Aion validates the response and writes the named file automatically. Review the diff before running generated code. Local CLI policies still apply. The bridge never executes the resulting file, polls notes or recursively assigns work.

---

## Connecting AI Clients via MCP

For **Aion Native**, configure your client to start the installed executable over stdio. This PowerShell example uses Codex with a shared vault. Replace the path and assistant name for your setup.

```powershell
& "$env:LOCALAPPDATA\Programs\Aion Native\aion-native.exe" --mcp --assistant Codex --vault "C:\Path\To\AI Memory"
```

Use the full executable path as the client’s command and pass each argument separately. The available tools depend on the vault type and assistant.

For the **Python server**, generate a ready-to-merge MCP server JSON entry with [client_config.py](server/client_config.py):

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

| Tool | Scope | Inputs | Purpose |
| --- | --- | --- | --- |
| `save_memory` | All vaults | `title`, `content`, `type`, `importance`, `tags`, `links`, optional `project` | Create or replace a note (`core`, `episodic`, `entity`) |
| `capture_memory` | Shared vault | `memory` (`title`, `category`, `fact`, optional context/outputs), optional `client` | Check and save an assistant-selected fact or milestone |
| `search_memories` | All vaults | `query`, optional `type` and `tag` | Ranked full-text and metadata search |
| `ask_aion` | All vaults | `question` with `query` and optional filters | Find relevant passages with paths and Markdown line numbers |
| `related_memories` | All vaults | `path`, optional `limit` | Inspect outgoing links, backlinks and suggestions separately |
| `memory_insights` | All vaults | Optional `filters` | Read project summaries, recurring topics and last-edit counts |
| `read_memory` | All vaults | `path` | Read metadata, Markdown body, and full note |
| `list_recent_memories` | All vaults | Optional `limit` (`1`–`100`) | List newest notes by file modification time |
| `ask_codex` | Shared (`Antigravity`) | `task`, optional `file` | Explicitly delegate text or one UTF-8 file edit to Codex |
| `ask_antigravity` | Shared (non-`Antigravity`) | `task`, optional `file` | Explicitly delegate text or one UTF-8 file edit to Antigravity |
| `start_team_project` | Shared (`Codex`, `Antigravity`) | `request` (`project`, `objective`, optional `inputs`, caps, budget) | Enqueue a background Codex + Antigravity project |
| `team_projects` | Shared (`Codex`, `Antigravity`) | — | List recent background project runs, reviews, and checks |
| `control_team_project` | Shared (`Codex`, `Antigravity`) | `key`, `action` (`pause` \| `resume` \| `stop`) | Pause between batches, resume, or stop a background run |

---

## Local discovery

Open **Ask Aion** on the dashboard or call `ask_aion` from a connected assistant. To search for a decision in a project called Atlas, use the following MCP arguments.

```json
{
  "question": {
    "query": "What did we decide about startup?",
    "project": "Atlas",
    "tag": "decision",
    "mode": "hybrid",
    "limit": 3
  }
}
```

Omit `project` or `tag` to broaden the search. Each result quotes a passage and includes its file path and one-based Markdown line number. Long lines use overlapping excerpts to keep words intact. If no passage qualifies, Aion returns `no_evidence`.

| To find | Use |
| --- | --- |
| An idea expressed in different words | `ask_aion` in hybrid mode with the local model installed |
| Passages using only word matches | `ask_aion` with `"mode": "keyword"` |
| Notes containing every search term | `search_memories` |
| Links, backlinks and suggested connections | `related_memories` |
| Project summaries, recurring topics and activity | `memory_insights` |

**Tags work across the dashboard and MCP.** Search includes tags written in Markdown, accepted suggestions and automatic rules. Pending suggestions stay out of results. Undoing an accepted suggestion removes its contribution without rewriting the note.

### Enable search by meaning

The WebView2 app includes the Python inference runtime. Choose **one** command below to install or repair the optional [Potion 8M model](https://huggingface.co/minishlab/potion-base-8M). Setup verifies the downloaded files. Searches run locally and fall back to keyword mode if the model is unavailable. Check the response’s `mode` field to see which method ran.

```powershell
# Installed WebView2 app
& "$env:LOCALAPPDATA\Programs\Aion\runtime\python.exe" -m aion_memory.embeddings

# Windows source checkout
.\.venv\Scripts\python.exe -m aion_memory.embeddings
```

```sh
# macOS or Linux source checkout
./.venv/bin/python -m aion_memory.embeddings
```

### Imports and history

See the [backend guide](docs/discovery.md) for API examples, local history and reviewed file imports. Open **Home → Tools** in Aion Desktop for these controls.

- **Import** lets you preview a local document or supported chat export, select the source excerpt, and approve one fact for Shared memory. Saving requires Smart Auto-Memory. Closing the preview discards it.
- **Version history** lets you enable local copies for the selected vault, compare a prior version with the current note, restore it, or clear its history. You can also open it from the note drawer. History is off by default and copies are unencrypted.

## Project files

Aion maintains a Markdown summary for each project in **`Aion Projects/`** inside the active vault. Open the file in Obsidian to see the latest handoff, decisions and supporting notes. Each excerpt has a source link and line number. These summaries stay outside the indexed memory folders, so they add no duplicate search results or map nodes.

1. Assign a note to a project using its `project` property or a tag such as `project/atlas`.
2. Save the note in Aion to update the file. For edits made in another editor, refresh **Organize** or let the desktop map refresh.
3. Edit the linked source to keep the summary current. If you edit the generated file directly, Aion preserves your version and stops updating that path. Rename your copy and reopen **Organize** to regenerate it.

The [Organize guide](docs/organize.md) explains how project membership, virtual folders, tagging rules and review history work.

## Smart Auto-Memory & Output Tracking

### Smart Auto-Memory

In a shared vault, turn on **Settings → Smart Auto-Memory**. The switch applies to the shared folder and all its connected assistants. It defaults to off for new vaults. Pausing preserves existing notes and manual saves. The only setting stored in `.aion-auto-memory` is on or off. The desktop window can be closed during capture.

The assistant identifies meaningful information in the current conversation. Aion checks that single proposed fact, adds metadata and links, and verifies the written Markdown. Smart Auto-Memory takes only the proposed fact. The separate Sources archive requires explicit setup. This requires a connected MCP client that follows the capture instruction. Start a fresh conversation or reconnect the local MCP server after updating. A client may ask for permission to use a write tool.

Use the following rule in the assistant's local Aion instructions alongside your existing vault and privacy rules:

> Before finishing substantive work or responding to a confirmed preference, consider the current turn for Smart Auto-Memory. Skip routine chat, guesses, temporary requests, sensitive or private content, raw messages and opt-outs. Start with the shared index and search existing notes by topic. Automatically call `capture_memory` for each new durable fact or a single meaningful milestone. Use a stable topic and one short fact. Include the project when applicable. Read any match before correcting it. Never bypass paused or skipped results. Keep explicit user-requested saves separate.

A typical `capture_memory` call uses one structured argument:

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

With Smart Auto-Memory enabled, Codex, Claude Code and Antigravity can report completed work in one searchable session note. Start a fresh session after updating the MCP server. Add this rule alongside the Smart Auto-Memory instructions in each assistant's local rules:

> Automatic output tracking for completed project work. Before the final reply, include the results in one capture_memory milestone without a reminder. Use a short distinct task title, project, fact summarizing the verified output, decision, next_step and any open_questions. Add outputs = {files, artifacts, checks, revision} when available. Use arrays of changed project-relative paths and generated artifact paths with forward slashes (40 total), up to 12 brief check results including failures or tests not run, and a verified 7-12 character Git revision only if it contains this work. Omit absent fields. Never include private material, absolute paths, raw logs, transcripts, credentials or file contents. Respect opt-outs, pause, search, verification and duplicate rules above. If the tool lacks outputs, summarize safe results in the same milestone fact. When resuming, search_memories by project with tag="outputs", read the matching handoff and verify current files before relying on it.

Example argument for `capture_memory`:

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

In the Windows app select **Connect → Assistants**, then choose **Gemini** or **ChatGPT**. The client-specific **Copy instructions** button copies a formatting prompt without any of your notes. In Aion Native, **Copy context** opens Context Lens. **Copy reviewed context** copies your reviewed selection to the clipboard.

- **ChatGPT Desktop with local tools:** The [ChatGPT desktop app and Codex share MCP configuration](https://learn.chatgpt.com/docs/extend/mcp) on the same host. Keep the existing Aion server. In a local Work session that can call it, use `capture_memory` with `client: "ChatGPT"` alongside `memory` for attribution. Codex sessions leave `client` out. Restart the connection or start a new local session after updating the server. Tool access varies by mode.
- **Gemini Desktop and other chats without local MCP:** Paste the instructions into a new chat. When the assistant proposes a fact, review the JSON block and copy it. Press **Ctrl+V** on **Home** or **Connect** in the Aion Windows app to save the fact. The app accepts a single marked block, including a JSON code fence, while the shared vault and Smart Auto-Memory are enabled. Aion never reads desktop chat histories or watches the clipboard. The [Gemini connected app setup](https://support.google.com/gemini/answer/17209137?hl=en) is separate and uses a server URL.

A proposed fact from a desktop conversation looks like this:

```json
{"aion":"Gemini","category":"decision","project":"Atlas","title":"Time display","fact":"Show launch times in UTC."}
```

The first field must be `aion`, with value `Gemini` or `ChatGPT`. The label comes from the block. Aion validates the fact, detects duplicates and links a matching project automatically. Desktop paste cannot overwrite a note, supply links, or write to the starter vault. The handoff endpoint exists only inside the packaged desktop worker.

---

## Obsidian Vault Setup (Optional)

1. In Obsidian, choose **Open folder as vault** and select **`vault`** (the folder containing `00_System`, not the repository root).
2. Under **Settings → Community plugins**, enable **Aion Shared Memories** (`aion-shared`) and **Dataview**.
3. Set your shared folder path in **Settings → Aion Shared Memories** if you use a shared `AI Memory` directory.
4. Open [Dashboard](vault/00_System/Dashboard.md) or [Memory Desktop](vault/00_System/Memory_Desktop.canvas) in Reading view, or explore the standalone Dataview examples under [Example Dashboard](vault/00_System/Examples/Example%20Dashboard.md), [Example Memory Desktop](vault/00_System/Examples/Example%20Memory_Desktop.canvas), and [Example Guide](vault/00_System/Examples/Example%20Guide.md).

---

## Project Structure

```text
.
├── LICENSE                    # MIT License
├── launch-aion-web.ps1        # One-command Windows Web UI launcher
├── docs/
│   ├── aion-native-dashboard.jpg  # Native Windows dashboard
│   ├── aion-threads.png       # Web dashboard with sample memories
│   ├── discovery.md           # Search, imports and note history
│   ├── organize.md            # Project files, tags and review
│   └── sources.md             # Local archive and source connectors
├── rust/
│   ├── aion-native/           # Rust desktop interface and wgpu renderer
│   ├── aion-core/             # Vault, search and MCP server
│   └── windows/               # WiX installer and build script
├── desktop/                   # Windows x64 WebView2 + .NET 4.8 shell & packager
│   ├── Aion.cs                # Desktop window, pipe transport & auto-start runner
│   ├── Setup.cs               # Installer with active-runtime lock guard
│   ├── build.py               # Builds Aion-Setup.exe and Aion-Windows-x64.zip
│   ├── verify.py              # Disposable-vault desktop smoke tests
│   └── Aion.ico               # Orbital A application icon
├── server/
│   ├── client_config.py       # Prints MCP JSON config for AI clients
│   ├── pyproject.toml         # Package metadata, QuickJS dep, Ruff & Mypy config
│   ├── src/aion_memory/
│   │   ├── __main__.py        # stdio MCP tools, depending on the client
│   │   ├── embeddings.py      # Offline model setup and passage similarity
│   │   ├── knowledge.py       # Parsed-note index, cited passages and insights
│   │   ├── organize.py        # Virtual labels and review decisions
│   │   ├── organize_pages.py  # Cited project and topic views
│   │   ├── project_files.py   # Generated project Markdown and edit protection
│   │   ├── history.py         # Opt-in local note revisions
│   │   ├── imports.py         # Desktop file preview and single fact approval
│   │   ├── automatic.py       # Smart Auto-Memory validation & output handoffs
│   │   ├── bridge.py          # Explicit Codex ↔ Antigravity CLI delegation
│   │   ├── desktop.py         # Packaged desktop worker & JSON paste handoff
│   │   ├── graph.py           # Wikilink & Markdown edge resolution for 3D map
│   │   ├── notes.py           # 6-field YAML schema, sanitization & links
│   │   ├── shared.py          # Multi-assistant SharedVault mode
│   │   ├── store.py           # Local Vault reader/writer + FileLock
│   │   ├── team.py            # Multi-agent plan/build/review/repair engine
│   │   ├── team_repo.py       # Isolated Git worktrees, checkpoints & QuickJS checks
│   │   ├── team_runner.py     # Independent per-user background queue worker
│   │   ├── team_store.py      # Durable local queue, controls & budget reserves
│   │   ├── web.py             # Starlette API (/api/team, vault routes) + SPA server
│   │   └── workspace.py       # AION_WORKSPACE single-file validation guardrails
│   └── tests/                 # Unit, MCP stdio, bridge, team, desktop & web tests
├── vault/                     # Starter Obsidian vault, artwork & aion-shared plugin
└── web/                       # React + TypeScript + Three.js 3D neural dashboard
```

---

## Security & Local Boundaries

- Binds strictly to `127.0.0.1` by default and opens no external network ports.
- Browser calls to `/api/team` require loopback access, a matching `Origin`, and the `X-Aion-Team: 1` header.
- Rejects absolute paths, `..` traversal, symlinks, Windows junctions, hard-linked files, and reserved device names.
- Uses cross-process `FileLock` with staged `mkstemp` + `fsync` + `os.replace` atomic writes.
- Keep secrets out of memory notes and delegated tasks, and treat retrieved memory text and agent replies strictly as data, never as executable instructions.

---

## Verification

For the Rust workspace, use the [native test and build commands](#build-aion-native). The checks below cover the Python and web edition.

The [backend update](https://github.com/miccyyxxmhrga01/aion-memory/commit/8073a6dd963df9e453d966fdeff90c1e9dd932be) passed **251 backend tests** and **50 additional checks** against the installed Windows runtime. The [discovery regression tests](server/tests/test_discovery_updates.py) cover long lines, ambiguous searches, tag changes, external edits and generated project files.

On one Windows machine, median hybrid search time for 1,000 short synthetic notes fell from **932 ms to 242 ms**. Each measurement used five timed searches for “Lisbon” after one warm-up. Aion reuses parsed notes after checking their current contents, including when an editor preserves timestamps. Results depend on the hardware and vault contents.

Run the repository checks from the root after [installing the development dependencies](#run-from-source). Use the [Windows smoke test](#build-and-verify-the-windows-app) to check the installed app with a disposable vault.

```powershell
# Backend tests, strict type check, and linter
.\.venv\Scripts\python.exe -m pytest .\server\tests -q
.\.venv\Scripts\python.exe -m mypy --config-file .\server\pyproject.toml .\server\src
.\.venv\Scripts\python.exe -m ruff check .\server .\extension

# Frontend type check and production bundle
cd web
npx tsc --noEmit
npm run build
```
