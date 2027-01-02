# Aion Memory

Keep project decisions, preferences, and handoffs in one local Markdown vault. Connect assistants through the Model Context Protocol (MCP), then open the same notes in Aion, Obsidian, or any text editor.

## Install on Windows

[Download Aion Native v0.3.0 for Windows x64](https://github.com/miccyyxxmhrga01/aion-memory/releases/download/native-v0.3.0/Aion-Native-0.3.0-x64.msi) · [SHA-256 checksum](https://github.com/miccyyxxmhrga01/aion-memory/releases/download/native-v0.3.0/Aion-Native-0.3.0-x64.msi.sha256) · [Release notes](https://github.com/miccyyxxmhrga01/aion-memory/releases/tag/native-v0.3.0)

The unsigned MSI includes the desktop app and MCP server. Windows may show an unknown publisher warning. Run the installer, open **Aion Native** from Start, then create a memory or [choose an existing vault](docs/guide.md#quick-start).

**The installer uses the earlier Universe interface.** Build from `main` to try the views below.

## Native preview

Both images show the development build rendering a synthetic vault.

![Brain view with a luminous neural network, spinal cord, and branching nerve roots](docs/aion-native-brain.png)

- **Brain** opens full-window. Drag to orbit, Shift-drag to pan, scroll to zoom, and press Home to reset.
- **Galaxies** places notes around an orbiting disk. Hover to reveal a name or select a note to inspect its connections.
- **Timeline** filters the graph by recorded activity. Note text reflects the current file, even when viewing an earlier date.

![Galaxies view with a tilted gold accretion disk and tiny stars surrounding a dark core](docs/aion-native-galaxies.png)

From Home, press **Ctrl+K** to search or **Ctrl+J** to ask a question and inspect cited passages. Use the gear for settings, including reduced motion.

## Build from source

Install the Windows x64 MSVC Rust toolchain and Visual Studio C++ Build Tools. From the repository root in PowerShell, run the tests and launch Aion with the [starter vault](vault/).

```powershell
cargo test --manifest-path rust/Cargo.toml --workspace --release --locked
cargo run --manifest-path rust/Cargo.toml --release --locked -p aion-native -- --vault .\vault
```

## Guides

- [Connect MCP clients](docs/guide.md#connecting-ai-clients-via-mcp) · [Automatic memory and output tracking](docs/guide.md#smart-auto-memory--output-tracking)
- [Project scope and citations](docs/context-lens.md) · [Security and local boundaries](docs/guide.md#security--local-boundaries)
- [Web and WebView2 setup](docs/guide.md#web-dashboard-and-webview2-desktop-app) · [Obsidian setup](docs/guide.md#obsidian-vault-setup-optional)
- [Search](docs/discovery.md) · [Organize notes](docs/organize.md) · [Import sources](docs/sources.md) · [Verification](docs/guide.md#verification)

Project filters limit the context you review. Connected MCP clients may still have vault-wide access. Keep secrets out of shared notes.

[MIT License](LICENSE)
