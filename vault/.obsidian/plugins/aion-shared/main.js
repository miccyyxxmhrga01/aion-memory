"use strict";

const { Plugin, PluginSettingTab, Setting, MarkdownRenderChild, parseYaml } = require("obsidian");
const fs = require("node:fs/promises");
const path = require("node:path");

// No paths or executable queries are accepted from Markdown.
const pages = new Map([
  ["00_System/Dashboard.md", ["recent", "priority", "entities"]],
  ["00_System/Views/Core Memory.md", ["core"]],
  ["00_System/Views/Recent Logs.md", ["sessions"]],
  ["00_System/Views/Active Projects.md", ["projects"]],
]);
const prefix = /^\d{4}-\d\d-\d\d(?: \d{6})? - (Claude|Codex|Antigravity|ChatGPT|Gemini) - /;
const date = new Intl.DateTimeFormat("en-GB", {
  day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit",
});

async function directory(dir) {
  const info = await fs.lstat(dir);
  if (!info.isDirectory() || info.isSymbolicLink() || path.relative(dir, await fs.realpath(dir))) {
    throw new Error("Invalid Aion folder");
  }
}

async function properties(file) {
  const handle = await fs.open(file, "r");
  try {
    const lines = [];
    let size = 0;
    for await (const raw of handle.readLines({ highWaterMark: 1024, autoClose: false })) {
      const line = raw.replace(/^\uFEFF/, "");
      if (!lines.length && line !== "---") return {};
      if (lines.length && line === "---") return parseYaml(lines.slice(1).join("\n")) ?? {};
      size += line.length + 1;
      if (size > 65536) throw new Error("Oversized metadata");
      lines.push(line);
    }
    if (lines.length) throw new Error("Missing frontmatter delimiter");
    return {};
  } finally {
    await handle.close();
  }
}

// Only retain display fields. Reuse unchanged headers across all visible blocks.
async function readIndex(root, previous) {
  if (!root || !path.isAbsolute(root) || path.basename(root) !== "AI Memory") {
    throw new Error("Missing shared folder");
  }
  await directory(root);
  const index = await fs.lstat(path.join(root, "Memory Index.md"));
  if (!index.isFile() || index.isSymbolicLink()) throw new Error("Missing index");
  const notes = new Map();
  let skipped = 0;
  for (const folder of ["Memories", "Sessions"]) {
    const dir = path.join(root, folder);
    await directory(dir);
    for (const entry of await fs.readdir(dir, { withFileTypes: true })) {
      const name = entry.name;
      if (!entry.isFile() || !/^[^ .].*\.md$/.test(name)) continue;
      const file = path.join(dir, name);
      try {
        const stat = await fs.lstat(file);
        if (!stat.isFile() || stat.nlink !== 1 || path.relative(file, await fs.realpath(file))) continue;
        const cached = previous.get(file);
        if (cached && cached.time === stat.mtimeMs && cached.changed === stat.ctimeMs) {
          notes.set(file, cached);
          continue;
        }
        const fields = await properties(file);
        const kind = folder === "Sessions" ? "episodic" : (fields.type ?? "core");
        if ((folder === "Memories" && !["core", "entity"].includes(kind)) ||
            (folder === "Sessions" && fields.type && fields.type !== kind)) {
          skipped++;
          continue;
        }
        const tags = [].concat(fields.tags || []).filter(t => typeof t === "string")
          .map(t => t.trim().replace(/^#/, "")).filter(Boolean);
        notes.set(file, {
          file, title: name.slice(0, -3).replace(prefix, ""), kind,
          author: typeof fields.assistant === "string" ? fields.assistant : name.match(prefix)?.[1] || "—",
          tags: [...new Set(tags)], importance: fields.importance || "medium",
          time: stat.mtimeMs, changed: stat.ctimeMs,
        });
      } catch {
        skipped++;
      }
    }
  }
  const sorted = [...notes.values()].sort((a, b) => b.time - a.time || a.file.localeCompare(b.file));
  return { notes, sorted, skipped };
}

function rowsFor(view, notes) {
  const core = notes.filter(n => n.kind === "core");
  const active = notes.filter(n => n.kind === "entity" && n.tags.includes("active"));
  switch (view) {
    case "recent":
      return [["Memory", "Kind", "Saved by", "Last edit"],
        notes.slice(0, 10).map(n => [n, n.kind, n.author, date.format(n.time)])];
    case "priority":
      return [["Memory", "Tags", "Saved by"], core.filter(n => n.importance === "high")
        .map(n => [n, n.tags.map(t => "#" + t).join(" ") || "—", n.author])];
    case "entities": {
      const groups = new Map();
      for (const note of active) {
        const tags = note.tags.filter(tag => tag !== "active");
        for (const tag of tags.length ? tags.map(t => "#" + t) : ["Untagged"]) {
          if (!groups.has(tag)) groups.set(tag, []);
          groups.get(tag).push(note);
        }
      }
      return [["Tag", "Active entities", "Count"], [...groups.keys()].sort()
        .map(tag => [tag, groups.get(tag), groups.get(tag).length])];
    }
    case "sessions": return [null, notes.filter(n => n.kind === "episodic").slice(0, 10)];
    case "projects": return [null, active.filter(n => n.tags.includes("project"))];
    case "core": {
      const rank = { high: 0, medium: 1, low: 2 };
      return [null, core.sort((a, b) => rank[a.importance] - rank[b.importance])];
    }
  }
}

function link(parent, note) {
  parent.createEl("a", {
    cls: "aion-note", text: note.title,
    href: "obsidian://open?path=" + encodeURIComponent(note.file),
    attr: { "aria-label": path.basename(note.file, ".md") },
  });
}

function render({ el, view }, data) {
  el.empty();
  if (!data) {
    el.createDiv({ cls: "aion-status", text: "Shared folder unavailable. Check the Aion folder in the plugin settings. Retrying automatically." });
    return;
  }
  const [columns, rows] = rowsFor(view, data.sorted);
  if (data.skipped) el.createDiv({ cls: "aion-status", text: "Unreadable notes skipped · " + data.skipped });
  if (!rows.length) {
    el.createDiv({ cls: "aion-status", text: "No matching shared notes yet." });
  } else if (!columns) {
    const list = el.createEl("ul");
    for (const note of rows) link(list.createEl("li"), note);
  } else {
    const table = el.createEl("table", { cls: "dataview aion-table" });
    const header = table.createEl("thead").createEl("tr");
    for (const text of columns) header.createEl("th", { text });
    const body = table.createEl("tbody");
    for (const row of rows) {
      const tr = body.createEl("tr");
      for (const value of row) {
        const cell = tr.createEl("td");
        if (Array.isArray(value)) {
          value.forEach((note, i) => {
            if (i) cell.append(", ");
            link(cell, note);
          });
        } else if (typeof value === "object") link(cell, value);
        else cell.textContent = String(value);
      }
    }
  }
}

class AionSharedSettingTab extends PluginSettingTab {
  constructor(app, plugin) {
    super(app, plugin);
    this.plugin = plugin;
  }

  display() {
    const { containerEl } = this;
    containerEl.empty();
    containerEl.createEl("h2", { text: "Aion Shared Memories" });

    new Setting(containerEl)
      .setName("Shared AI Memory folder")
      .setDesc("Absolute path to the shared AI Memory folder containing Memory Index.md.")
      .addText((text) =>
        text
          .setPlaceholder("C:\\Path\\To\\AI Memory")
          .setValue(this.plugin.root || "")
          .onChange(async (raw) => {
            const value = raw.trim();
            this.plugin.root = value;
            await this.plugin.saveData({ folder: value });
            this.plugin.data = undefined;
            await this.plugin.refresh();
          })
      );
  }
}

module.exports = class AionShared extends Plugin {
  async onload() {
    this.root = (await this.loadData())?.folder;
    this.blocks = new Set();
    this.addSettingTab(new AionSharedSettingTab(this.app, this));
    this.registerMarkdownCodeBlockProcessor("aion-shared", (source, el, ctx) => {
      const view = source.trim();
      if (!pages.get(ctx.sourcePath)?.includes(view)) return;
      const block = { el, view };
      const child = new MarkdownRenderChild(el);
      ctx.addChild(child);
      this.blocks.add(block);
      child.register(() => this.blocks.delete(block));
      if (this.data !== undefined) render(block, this.data);
      else el.setText("Reading shared memories…");
      this.refresh();
    });
    this.registerInterval(window.setInterval(() => this.refresh(), 5000));
    this.registerDomEvent(window, "focus", () => this.refresh());
  }

  async refresh() {
    if (this.busy || !this.blocks.size) return;
    this.busy = true;
    try {
      const previous = this.data;
      const data = await readIndex(this.root, previous?.notes || new Map()).catch(() => null);
      if (data === previous || (data && previous && data.skipped === previous.skipped &&
          data.sorted.length === previous.sorted.length && data.sorted.every((n, i) => n === previous.sorted[i]))) return;
      this.data = data;
      for (const block of this.blocks) render(block, data);
    } finally {
      this.busy = false;
    }
  }

  onunload() {
    for (const { el } of this.blocks) el.empty();
    this.blocks.clear();
    this.data = undefined;
  }
};
