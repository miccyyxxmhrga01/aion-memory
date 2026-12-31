# Context Lens

These steps describe the Universe workspace in [Aion Native 0.3.0 for Windows](https://github.com/miccyyxxmhrga01/aion-memory/releases/tag/native-v0.3.0).

## Prepare a handoff

1. Start in **Universe**. From the original dashboard choose **Context Lens**. Other routes include **Copy context** in the toolbar and **Review in Lens** from a project.
2. Choose a project. **All projects** lets you browse without enabling export. Global notes and unassigned notes have separate scopes. Select one of these explicitly to work with it.
3. Search within the selection with **Ctrl+K**, pick a domain, or omit individual notes with **Omit**. The result count, list, map and preview follow the same selection. Restore omitted notes to bring them back. Changing projects clears filters and exclusions.
4. Open a star or list item to read the scoped text and see related memories that also passed the filters. **Open original in Memories** leaves the lens and opens the full source note. **Inspector → Highlight on dashboard** returns to the whole vault and highlights the result paths.
5. Choose **Review context**. Check the exact text, including paths, authors, decisions and next steps. Choose **Copy reviewed context** to copy it locally. The app rechecks the current selection before copying. If it changed, review it again.

A project filter is a retrieval aid. It cannot recognize every reference in prose. Check for sensitive text and unrelated details written inside a selected note before sharing. Copying uses the system clipboard. Aion does not send the preview to an assistant automatically.

## Read the map

Each star represents one eligible note. A note with several domain tags appears once and can be found through each matching domain. Counts can overlap. The first matched domain sets its initial color. Switching to **Brain** moves the same stars onto the native brain and nerve positions. Hover or select a star to emphasize its direct relationships. Threads come from resolved note links in either direction. Proximity alone creates no connection.

Drag to orbit, Shift-drag to pan and scroll to zoom. Double-click to reset the view. Use the labeled list or the arrow keys, Enter and Escape to explore without relying on color. Dense scenes reduce drawn detail. The list retains every result. On smaller screens, open **Domains** to reach the same filters. **Inspector** also controls grouping by domain or assistant, labels, threads, node glow, rotation and speed. **Reduce motion** skips morphs and stops automatic rotation.

## Focus and ask

Select a project to restrict the graph to its active notes. Choose a domain or type a task in the **Ctrl+K** filter to dim unrelated stars. Open a memory and choose **Focus on connections** to replace that task filter with the memory and its direct neighbors in scope. **Reset focus** retains the project and omissions. Choose **All projects** to leave project scope.

Use **Ctrl+J** to ask a question in the current selection. **Ask Aion** runs local passage retrieval. It uses local embeddings when available and supports keyword search without a model. Each source row corresponds to a highlighted star. Open it to check the quoted passage, line number, current note, path and links. The preview includes the full scoped notes behind those citations. Change the question to clear the previous answer. No query is sent to an external model.

## Time travel

Choose **Timeline** or enable **Time travel** in another layout. Set **From** and **To** to bound the recorded days. Drag the scrubber, step by one recorded day, or press **Play** and **Pause**. A note enters the graph at its first known event in that range. Rings identify activity on the current day. **Live** exits playback.

Recorded dates come from explicit creation, date and update fields plus available saved revisions in scope. Undated notes remain searchable in the live view. They appear as **Undated** in the details and context preview. A file's modification time never creates a timeline event. Without a recorded date or a saved revision, a note stays out of playback.

A missing archive, disabled history or an incomplete date limits what can be shown. Text and links are always current. The graph cannot reconstruct earlier versions, deleted notes or past project membership. Export is disabled until you leave time travel.

## How notes qualify

The lens reads the existing Markdown vault. It does not move notes, create domain folders or infer rules from prose.

- A project comes from the `project` field or an unambiguous `project/name` tag. A missing project does not make a note global. Use `scope: global` or `scope: user` to mark global notes.
- Use explicit tags such as `ui`, `backend`, `rules`, `preference`, `goal`, `decision`, `workflow`, `lesson`, `codebase` and `handoff`. The existing episodic type also contributes to Sessions. A tag such as `domain/printing` adds a custom domain. Unrecognized notes stay unclassified.
- Mark retired notes with `status: superseded` or `superseded_by`. Conflicting project metadata, inactive status and explicit inference or review flags withhold a note from active context. The original remains available in Memories. Saving a different project under an existing title fails safely. Use a distinct title for the new note. Notes without status retain compatibility with existing vaults.
- Links do not grant permission to include their destinations. Scoped output removes supported Markdown and wiki links. Open the original to inspect link targets and history.
- Native MCP clients can pass `project` to `search_memories`, `ask_aion` and `memory_insights`. These queries use the same project and status checks. Unscoped tools and direct `read_memory` calls retain their vault-wide access. Selecting a project in the UI does not change permissions for independent MCP clients.

## Verification

Run `cargo test --manifest-path rust/Cargo.toml --workspace --locked --release` from the repository root. The integration test starts separate local MCP processes with temporary notes and verifies attribution, project isolation, cited line numbers and the exported decision and next step. It requires no external model or personal vault.
