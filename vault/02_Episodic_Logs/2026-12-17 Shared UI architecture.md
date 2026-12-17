---
id: shared-ui-architecture-2026-12-17
type: episodic
created: 2026-12-17
updated: 2026-12-17
importance: medium
tags: [decision, ui, architecture]
---

# Shared UI architecture

We chose a dedicated local web application with an interactive 3D cortex centerpiece over relying solely on plain Obsidian-only views for [[Aion Memory Hub]].

## Rationale

- A local web UI exposes unified search, context-pack compilation, overview editing, and MCP client config export across all five assistants.
- Plain Markdown files in the vault remain the single source of truth, preserving Obsidian editing and [[Communication rules]].
