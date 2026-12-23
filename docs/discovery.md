# Aion discovery and desktop data controls

Open **Ask Aion** at the bottom of Home. Use **Include archived sources** to rank saved notes, imported conversations and file passages together. Select a citation to open the exact note line or highlighted line within the original message. **Show on brain** highlights each matching note or source once.

With the [optional local model](../README.md#local-discovery), “car wheels” can retrieve a passage about an automobile needing new tires. Without it, Aion matches keywords. Date filters apply to notes and dated messages. Project, tag and other note filters apply only to notes. The archive search includes all non-excluded sources in the selected vault.

Choose **First mention** or ask “When did we first discuss Atlas?” to sort by the earliest recorded evidence. Aion uses the note creation day, original message timestamp or live receipt time shown beside the result. Imported material with no parseable date comes last and is omitted from date ranges. A date on a note describes the file, so an edited passage may be newer. A match can be a paraphrase. Check the cited wording before attributing an idea.

On Home, **Group related notes** uses local similarity, recurring words and tags to place related notes near one another. Hover or focus a grouped note to see its label and peers. Source markers stay on the nerves. Turning the control off restores the usual positions. No Markdown or permanent links change.

Try “Show my timeline this month”, “Compare topic waves”, “Chart projects by month” or “Show notes about a launch on the brain”. A local command parser switches views and applies filters. Use **Search as text** to look for the literal phrase. The timeline can use creation or last edit dates. Each chart cell or wave point opens the contributing notes. In a note, review related entries before adding a link.

Discovery reads managed notes from the selected vault. It keeps the local model in memory and discards passage vectors after the request. Connected assistants can query shared notes over MCP. The optional [Sources archive](sources.md) and [Organize](organize.md) controls run in the local dashboard. Original conversations stay outside the MCP search results.

## Search and inspect notes

Send JSON by POST to the local server or the desktop bridge. Only the desktop bridge exposes import and history operations. Discovery accepts bodies up to 8 KiB.

| Route | Body example | Equivalent MCP call |
| --- | --- | --- |
| `/api/knowledge/ask` | `{"query":"Where is my vehicle?","limit":3}` | `ask_aion(question={"query":"Where is my vehicle?","limit":3})` |
| `/api/knowledge/related` | `{"path":"01_Core_Memory/Parking.md"}` | `related_memories(path="01_Core_Memory/Parking.md")` |
| `/api/knowledge/insights` | `{"project":"Atlas"}` | `memory_insights(filters={"project":"Atlas"})` |

**Ask Aion** ranks passages by word overlap, rare terms and local embedding similarity. The [model setup](../README.md#local-discovery) is optional. The response reports the actual mode, either `hybrid` or `keyword`. Request `"mode":"keyword"` to skip the model. The original `search_memories` tool still requires every query term.

Long lines use overlapping excerpts of up to 400 characters. Aion keeps words intact when they fit. For a short two-term hybrid query, a weak match on one word needs additional evidence from the passage. Search can still miss an ambiguous phrase. Include a distinguishing detail when checking a result.

Search filters include original tags and currently active [organizer tags](organize.md). Undoing a review removes its labels from future results. Each vault keeps a bounded in-memory index of parsed notes. Aion checks current file contents before reuse, including for edits that preserve timestamps. Closing the worker clears the index.

A query returns up to 25 numbered excerpts, one per note or archived message. Note results include title, vault-relative path, one-based Markdown line, excerpt and ranking score. Use a score to compare relevance and open the passage to verify the claim. An empty match returns `status: "no_evidence"`, a null answer and an empty source list.

Both Ask interfaces accept `"order":"first"`. Only the local dashboard route `POST /api/explore/ask` accepts `"include_archive":true`, `source_since` and `source_until`. Original hits include `source:<id>` in the path, turn ID, role, available author, date basis and line within the turn. The dashboard also uses `POST /api/explore/clusters` to get related note groups.

**Related memories** separates authored outgoing links and backlinks from suggested neighbors. Suggestions include the reasons for the match. Connections can come from a common project, tags, repeated terms or similar meaning. The operation never inserts links into Markdown.

**Insights** groups matching notes by project, author and tag. It counts each note once on its latest local modification date. Project summaries quote the latest structured handoff when available and otherwise show excerpts from recent notes. Recurring terms suggest topic groups without modifying the originals.

Both Ask and Insights accept optional `project`, `assistant`, `type`, `tag`, `since` and `until` filters. Use inclusive ISO dates such as `2026-12-01` for the last two fields. Filters apply to the selected vault before ranking.

## Preview a file on desktop

In Aion Desktop, open **Home → Tools → Import** in the Shared vault. Choose or drop one file, review the source, and write the single fact you want to share. Check the approval box and choose **Save fact**. Changing the draft or source clears approval. The preview stays in memory until you close it.

1. Send `{"name":"sample.md","content":"<base64 file bytes>"}` to `/api/desktop/import/preview`. Pass a filename only. Aion accepts TXT, Markdown, supported JSON conversation exports, DOCX and unencrypted PDFs with a text layer. Scanned images need separate OCR. A file can contain up to 4 MiB. PDF previews allow up to 40 pages.
2. Read the returned `entries` as untrusted plain text. Each has `text`, `source` and `role`. Check `truncated` because preview stops at 200 entries or 120,000 characters. The server keeps no copy of the preview. Nothing has entered a vault.
3. For one fact the user approves, send the reviewed wording to `/api/desktop/import/promote`. Supply the source label from the entry. Attribution is a client declaration, not proof of origin.

```json
{
  "approved": true,
  "source": "Markdown",
  "title": "Atlas highlight color",
  "fact": "Atlas uses blue highlights for selected items.",
  "category": "decision",
  "project": "Atlas"
}
```

Promotion requires a shared vault with Smart Auto-Memory enabled. It follows the usual filtering and duplicate checks. Only a `created` result writes a new note. Aion labels the author as `Import` and adds source tags. Approved facts become available to normal search, assistants and Connect. Never approve private details or entire conversations.

## Keep prior versions on this computer

In Aion Desktop, open **Home → Tools → Version history** or choose **Version history** in a memory drawer. Turn on **Keep previous versions** for the active vault. Select a note and a saved version to compare the text. **Show properties** includes the Markdown front matter. Restoring replaces the whole file, including properties. Both restore and clear require confirmation.

History defaults to off for managed notes in both Shared and Starter. The desktop preference persists per Windows user and vault and takes precedence over `AION_HISTORY=1`, which still enables history if no explicit choice exists. Aion writers using this build check the preference before writing. The private desktop status lists `history_enabled`. POST `{"enabled":true}` or `{"enabled":false}` to `/api/desktop/history/settings` to change it.

Before replacing a note, Aion saves the previous Markdown outside the vault, under `%LOCALAPPDATA%/Aion/history` on Windows or `~/.local/share/Aion/history` by default elsewhere. Each note has a limit of 20 versions and 4 MiB total. Saving a note larger than 4 MiB with history enabled is rejected. A checksum detects accidental changes. Local history is unencrypted.

POST to `/api/desktop/history` using the exact current note path.

| Action | Additional fields | Effect |
| --- | --- | --- |
| `list` | None | Returns availability, prior versions and the current confirmation value in `expected` |
| `read` | `revision` | Reads the selected version as Markdown |
| `restore` | `revision`, `expected` | Restores the saved Markdown and retains the outgoing version |
| `forget` | `expected` | Clears all versions of this note and leaves its current Markdown in place |

List again before confirming any change. A stale confirmation fails if the note or its history changed, the desktop worker restarted, or the user switched vaults or changed history settings. Direct edits outside Aion enter history only when Aion next replaces the note. Disabling history leaves the archive in place. Clear history before deleting or moving a note outside Aion, because the controls require the original path and note identity.
