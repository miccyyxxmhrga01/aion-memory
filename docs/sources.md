# Source archive

Open **Home → Tools → Sources → Add source** in the local dashboard. Importing puts searchable text into a SQLite archive on this computer. Vault Markdown, reviewed facts and MCP tools remain separate. This feature does not read other applications’ private databases. Only add material you intend to keep.

Each vault path has its own database under `%LOCALAPPDATA%\Aion\sources` on Windows or `~/.local/share/Aion/sources` when that variable is unset. The archive stores extracted text, speakers, dates, source labels, message links and watched paths in plaintext. Protect it as you would the originals. File attachments, original binaries and formatting are omitted. Archive titles can appear on the dashboard and map.

## Read and manage

For semantic search across notes and archived messages, use **Ask Aion → Include archived sources**. See [discovery](discovery.md) for date handling and [evidence review](organize.md#review-evidence) for creating a cited memory or reviewing an update. Searching alone never promotes a source to a shared note.

- Search the archive by words, names, dates and source, then choose a speaker. Terms match within a single message and its metadata. Select a result to open its place in the conversation. Replies with a known parent have a **Parent** link. Copy a turn link to reopen it in the same local dashboard and vault. The host and port must still be valid. Only use those links locally.
- Dates supplied in exports appear beside their messages. Numeric WhatsApp dates remain in the original locale. If no original date exists, the archive shows import time for the thread. Live turns use local receipt time. Dates are descriptive, with no independent verification.
- **Exclude** erases the selected conversation or document and blocks subsequent updates to that item in its import. A small record of the exclusion remains. **Manage → Allow again** permits a future update or reimport. This does not restore erased text.
- **Manage → Remove** deletes a complete import, including any exclusions, and detaches watched folders. Stop paired recorders first if you want to prevent new live updates. Removing an archive entry leaves original files and provider accounts unchanged. An edited upload or a different source can be a new import.

## Files and folders

Choose a single file up to 23 MiB. Extract downloaded ZIP files yourself first. Split larger exports into valid JSON files by conversation. Text, Markdown, JSON and CSV use UTF-8. Text PDFs and DOCX files are limited to 4 MiB. PDFs must be unencrypted and have at most 40 pages. OCR applies to standalone PNG and JPEG images. On Windows, install an OCR language in system language settings. Aion invokes the local Windows OCR engine using Windows PowerShell. Tesseract on PATH is an optional fallback and is required on other platforms. No image is sent to an online provider.

Supported chat formats include ChatGPT conversation mappings with alternate replies, Claude chat messages, Gemini contents and parts, Telegram Desktop chat JSON, Discord channel JSON and messages CSV, and WhatsApp TXT with numeric dates. Exports vary by client. Only visible text and provided speaker information can be recovered. Some Google activity exports contain prompts alone. Discord bot messages use the assistant role.

**Watch folder** takes a full local path outside the active vault. Choose a dedicated folder. Every supported file beneath it is eligible, including nested documents, chat exports and images. Dot-prefixed entries, hidden Windows entries, links, junctions, hard-linked files and dependency folders are skipped. A scan checks up to 20,000 entries and processes up to ten new or changed files. More files are processed on subsequent checks. Aion checks modification times and sizes every 30 seconds while the dashboard is open on that vault. Browser background throttling may delay checks. Closing the dashboard pauses checks until the next launch. Use **Manage → Check now** to scan immediately. Unreadable files are skipped until modified. Removing a file from disk does not remove its archived text.

**Git history** requires Git on PATH and a trusted local repository root with a regular `.git` directory. Import reads up to 2,000 commits reachable from HEAD, including messages, author names, dates, commit IDs and changed file paths. The log is capped at 16 MiB and 30 seconds. Use a file import or watched folder for file contents. Git history refreshes when you import the same repository again.

## Online imports

Select **Add source → Online service**. Paste a token without an authorization prefix. Aion clears the token field on submission and uses the credential for this request only. Requests go over HTTPS to a fixed provider host. Aion does not follow redirects, log tokens or retain credentials. Reimport with a new token to refresh. The importer stops at 100 requests, 32 MiB of responses or a 90-second request budget. A failed request does not archive a partial selection.

| Service | Setup | Imported content |
| --- | --- | --- |
| Notion | Create an internal integration with read-content access and share the desired page with it. Enter its secret and the page UUID, with or without dashes. | The page title and nested text blocks, including table cells. Linked pages, child pages, databases and synced blocks are skipped. See [Notion block children](https://developers.notion.com/reference/get-block-children) and [API versions](https://developers.notion.com/reference/versioning). |
| Google Docs | Enable Google Docs API for your OAuth project. Obtain an access token for an account that can read the document, using the `https://www.googleapis.com/auth/documents.readonly` scope. Copy the document ID between `/d/` and the next slash in the URL. | Paragraph and table text across document tabs. See [Google Docs documents.get](https://developers.google.com/workspace/docs/api/reference/rest/v1/documents/get). |
| Readwise | Get your [Readwise access token](https://readwise.io/access_token). Enter comma-separated numeric book IDs to restrict the import. Leaving the field empty requests all highlights. | Highlights and their notes, grouped by book. See [Readwise export](https://readwise.io/api_deets). |

## Live conversations

**Sources → Live capture** opens the local receiver controls. Pair an explicitly selected tab or CLI session. The receiver accepts snapshots containing human and assistant text. Repeated snapshots do not duplicate a thread. Prior matching turns keep their receipt dates as replies arrive. The archive reflects submitted turns and cannot recover messages missing from the recording.

1. In **Home → Tools → Sources → Live capture**, choose **Start local receiver**. Copy the pairing code. Keep it private. The receiver accepts local updates for up to four hours and stops on vault switch or server shutdown.
2. Extract the optional Aion Live ZIP or use the `extension` folder in the Windows package. In Chrome or Edge, open the Extensions page, turn on Developer mode, select **Load unpacked** and choose the folder containing `manifest.json`.
3. Open the desired ChatGPT, Claude, Gemini or Grok conversation. In Aion Live, paste the code and choose **Start recording this tab**. The recorder skips turns already displayed when you start. It relies on page markup, so check the first exchange in **Sources → Archive**. Choose **Stop recording** before changing conversations. Stop the receiver in Aion when done.

For a CLI session, run `python extension/relay.py` and enter the code when prompted. The script reads UTF-8 JSON lines from standard input, one turn per line. For example, enter the following two lines and close standard input.

```jsonl
{"role":"user","text":"What did we name the sample project?"}
{"role":"assistant","text":"Atlas."}
```

The relay also accepts `AION_LIVE_CODE` from its process environment when standard input is piped. Use `--help` for provider labels. Supply only new turns you intend to archive. Each update resends the supplied session, up to 4,000 turns and 4 MiB total. A new relay starts a new thread.
