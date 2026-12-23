# Organize Aion notes

Open **Organize** in the local dashboard. Aion reads the selected vault’s managed notes, including session handoffs. Virtual folders appear in Organize and Explore. Accepted and automatic tags also work in Ask, search, related memories and insights through MCP. Pending suggestions stay out of these results. Tags and folders leave Markdown files intact. Approving a memory in Evidence writes to the selected vault.

## Read a living document

**Project docs** groups notes by project, ignoring differences in capitalization. A `project/name` tag supplies a project when the property is absent. An entity without either uses its title. Each document draws its latest handoff from one session, then lists decisions and other notes. Only that handoff supplies the highlighted next step.

**Topic hubs** groups tags and up to 60 recurring terms from titles and early note text. The reader links recurring terms to lines that mention them when available. **Folders** opens virtual collections by project, first topical tag or note type. **Ideas & beliefs** collects explicit statements from headings, tags or wording like “What if…” and “I believe…”. Check the source before attributing a view to someone. These are extracts and may include quoted speech.

Select a citation to open its source at the one-based Markdown line, counting frontmatter. Excerpts show at most 400 characters. **Markdown** opens a copyable snapshot with Obsidian links and line numbers. A copied snapshot stays as it was when copied.

Pages rebuild from current notes on open, after changes, on **Refresh**, and every 45 seconds while a document collection is visible. The review and settings screens wait for a manual refresh to avoid interrupting edits.

## Review evidence

Open **Evidence** to extract suggested facts from the current vault and its local archive. Aion looks for statements such as preferences, decisions, lessons and changes of setup in notes, documents and messages marked as user turns. Assistant replies do not supply new facts. This is a wording-based review aid and can miss context. Confirm the speaker and wording in the supporting passages.

- **New memory** groups identical statements and cites up to three passages. Edit the title, project and wording before saving. Shared vaults require Smart Auto-Memory and record the author as Import.
- **Approve update** replaces one identified line in a core memory and appends the supporting references. Aion checks for overlapping terms and evidence newer than the note’s last edit. It checks the note and evidence again before saving. Undated sources can suggest new memories but cannot establish a newer correction.
- **Dismiss** hides a suggestion. **Recent reviews** can undo dismissals and line replacements. Undo stops if the note has changed since approval. New memories remain ordinary notes. The local archive database stores review IDs, timestamps and the previous line for undo. Removing a source leaves already approved Markdown in place and its source link may stop working.

## Compare tag runs

In **Review → Tag runs**, choose the sample size and run the current rules and model. Aion uses stable note identities so changing settings and repeating the same sample on unchanged notes gives a comparable run. Coverage is the share of sampled notes with at least one pending or automatic tag. Rate a proposed tag **Correct** or **Incorrect**. Select the same rating again to clear it. Accuracy is the share marked correct among rated tags only. Ratings never apply tags. A changed or missing note cannot receive a new rating in an older run.

## Save and restore virtual folders

Open **Folders → Layouts & merge**. Save a named layout or choose two folders to preview a merge. Subfolders keep their relative names. Expand a layout to see each move before restoring it. Only notes that still match a saved identity can move. Files, tags and rules stay intact. Aion saves the current tree before each merge or restore so you can reverse the change. The local organizer settings retain the last ten layouts and ten tag runs per vault.

## Find the project files in Obsidian

Aion maintains one Markdown file per project under `Aion Projects/` in the active vault. Each excerpt links to its note and names its line. These summaries sit outside the memory folders so they do not create extra search results or brain nodes. Topic hubs and other collections remain dashboard views.

Saving or restoring a note in Aion updates the project files. Changes from another editor appear on the next desktop map refresh or when Organize reloads. Aion only rewrites files whose generated contents are intact. It removes an unchanged generated file when its last source disappears. If you edit a summary manually, Aion preserves your version and stops updating that path. Move that file to a different name and reopen Organize to generate a fresh copy.

## Set rules and choose a model

Go to **Rules & model** and choose a local model.

- **TF-IDF** is ready immediately. It measures weighted word overlap and suggests a tag from a similar note. Without useful tags it can suggest a recurring title word.
- **Potion 8M** uses the [optional offline discovery model](../README.md#local-discovery) to compare meaning. If the weights are unavailable, the dashboard reports that similarity rules and model suggestions are paused. Exact rules continue to work. Choose TF-IDF to resume similarity matching without downloading weights.
- **Exact rules only** disables similarity and neighbor suggestions.

Models compare the display title and first 1,600 body characters. They use only the active vault and discard user-derived vectors after the request. Neither model calls a remote inference service. Similarity scores measure relevance and cannot establish truth.

Choose **Add rule** and match text anywhere in the title or body, an exact project, an existing tag, or an example topic using **AI similarity**. Give the rule comma-separated tags, a virtual folder, or both. For example, match the topic “recovery from backup copies” and add the tag `recovery` and folder `Operations/Backups`.

By default a match goes to **Review**. Enable **Apply automatically** to apply virtual labels on every read. Choose **Save changes**. Up to 24 rules can apply. Every rule checks the original note, so one rule cannot trigger another. Tags accumulate and the first matching automatic folder wins. Accepted folder suggestions take precedence. Remove an automatic rule and save to clear labels supplied only by that rule.

## Review, undo and check freshness

In **Review → Suggestions**, compare each proposal with the quoted source. **Accept** adds the virtual labels and **Reject** dismisses that proposal for this note version. Use **History → Undo** to reverse either decision. Accepted labels remain until undone or the original note changes, including when you switch models.

**Review → Stale** shows notes with no local file edit or review in the configured interval, initially 90 days. **Mark current** starts a fresh interval without changing the file. You can undo this in History. Age signals a need to check the source. Copying or touching the file can reset its modification date.

## Local state and API

Aion stores settings and review decisions in one unencrypted JSON file per vault under `%LOCALAPPDATA%/Aion/organize` or `~/.local/share/Aion/organize`. The file contains rule text, virtual labels, review dates and hashes identifying reviewed note versions. It stores no note bodies or generated pages. A new path or content revision stops matching old decisions. Aion removes unmatched decisions on the next organizer save.

POST JSON to these routes over the desktop bridge or trusted local dashboard with the `X-Aion-Local: 1` header. Organizer requests return a refreshed view. Use the latest `expected` value to guard against intervening edits. Evidence uses a versioned suggestion ID. Request its view again after `accept`, `dismiss` or `undo`.

| Route | Body |
| --- | --- |
| `/api/organize/view` | `{}` |
| `/api/organize/settings` | `{"expected":"…","settings":{"days":90,"model":"tfidf","rules":[{"field":"similar","match":"restoring backups","tags":["recovery"],"folder":"Operations/Backups","automatic":false}]}}` |
| `/api/organize/decision` | `{"expected":"…","id":"…","outcome":"accept"}` |
| `/api/organize/tools` | `{"expected":"…","op":"sample","size":10}` |
| `/api/explore/evidence` | `{"action":"view","offset":0}` |

The settings request replaces the complete configuration. Valid model names are `tfidf`, `potion` and `rules`. Decision outcomes are `accept`, `reject`, `current` and `undo`. Use the ID returned in suggestions, the note’s stale field or review history, respectively.
