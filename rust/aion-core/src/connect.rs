use std::path::Path;

use chrono::Local;
use serde_json::json;

use crate::notes::{Importance, Kind, Note, VaultMode};
use crate::vault::Vault;

#[derive(Debug, Clone)]
pub struct PackSection {
    pub title: String,
    pub count: usize,
    pub char_count: usize,
}

#[derive(Debug, Clone)]
pub struct ContextPack {
    pub markdown: String,
    pub char_count: usize,
    pub token_estimate: usize,
    pub sections: Vec<PackSection>,
    pub updated_at: String,
}

fn format_notes_block(notes: &[&Note]) -> String {
    let mut parts = Vec::with_capacity(notes.len());
    for note in notes {
        let mut meta = vec![
            format!("path: `{}`", note.path),
            format!("importance: {}", note.metadata.importance.as_str()),
        ];
        if !note.metadata.tags.is_empty() {
            let t = note
                .metadata
                .tags
                .iter()
                .map(|tag| format!("#{tag}"))
                .collect::<Vec<_>>()
                .join(", ");
            meta.push(format!("tags: {t}"));
        }
        if let Some(ref a) = note.assistant {
            meta.push(format!("assistant: {a}"));
        }
        if let Some(ref p) = note.project {
            meta.push(format!("project: {p}"));
        }
        parts.push(format!(
            "### {}\n_{}_\n\n{}",
            note.display_title,
            meta.join(" · "),
            note.content.trim()
        ));
    }
    parts.join("\n\n")
}

/// Compile a ready-to-paste Context Pack for web AI chats (ChatGPT, Gemini, Claude).
pub fn compile_context_pack(vault: &Vault) -> ContextPack {
    let updated_at = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let vault_name = vault
        .root()
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("vault");
    let mut blocks = vec![format!(
        "# Aion Memory Context Pack\n_Mode: {} · Vault: {vault_name} · Generated: {updated_at}_",
        vault.mode().as_str()
    )];
    let mut sections = Vec::new();

    if vault.mode() == VaultMode::Shared {
        for filename in ["About Me.md", "Rules & Instructions.md"] {
            if let Ok(note) = vault.read_memory(filename) {
                let content = note.content.trim();
                if !content.is_empty() {
                    let title = filename.trim_end_matches(".md");
                    let block = format!("## {title}\n\n{content}");
                    sections.push(PackSection {
                        title: title.to_string(),
                        count: 1,
                        char_count: block.len(),
                    });
                    blocks.push(block);
                }
            }
        }
    }

    let notes = vault.scan_notes();

    let high_core: Vec<&Note> = notes
        .iter()
        .filter(|n| n.metadata.kind == Kind::Core && n.metadata.importance == Importance::High)
        .collect();
    if !high_core.is_empty() {
        let block = format!(
            "## High-Priority Core Memories\n\n{}",
            format_notes_block(&high_core)
        );
        sections.push(PackSection {
            title: "High-Priority Core Memories".into(),
            count: high_core.len(),
            char_count: block.len(),
        });
        blocks.push(block);
    }

    let mut active_entities: Vec<&Note> = notes
        .iter()
        .filter(|n| n.metadata.kind == Kind::Entity && n.metadata.tags.iter().any(|t| t == "active"))
        .collect();
    active_entities.sort_by_key(|n| {
        let is_proj = n.metadata.tags.iter().any(|t| t == "project");
        (!is_proj, std::cmp::Reverse(n.mtime_ms))
    });
    if !active_entities.is_empty() {
        let block = format!(
            "## Active Projects & Entities\n\n{}",
            format_notes_block(&active_entities)
        );
        sections.push(PackSection {
            title: "Active Projects & Entities".into(),
            count: active_entities.len(),
            char_count: block.len(),
        });
        blocks.push(block);
    }

    let recent_sessions: Vec<&Note> = notes
        .iter()
        .filter(|n| n.metadata.kind == Kind::Episodic)
        .take(5)
        .collect();
    if !recent_sessions.is_empty() {
        let block = format!(
            "## Recent Sessions\n\n{}",
            format_notes_block(&recent_sessions)
        );
        sections.push(PackSection {
            title: "Recent Sessions".into(),
            count: recent_sessions.len(),
            char_count: block.len(),
        });
        blocks.push(block);
    }

    let markdown = format!("{}\n", blocks.join("\n\n").trim());
    let char_count = markdown.chars().count();
    let token_estimate = if char_count == 0 {
        0
    } else {
        (char_count + 3) / 4
    };

    ContextPack {
        markdown,
        char_count,
        token_estimate,
        sections,
        updated_at,
    }
}

/// Generate a ready-to-paste MCP server JSON entry for the native Rust `aion-native.exe`.
pub fn mcp_config_json(exe_path: &Path, vault_path: &Path, assistant: &str) -> String {
    let exe = exe_path.to_string_lossy().to_string();
    let vault = vault_path.to_string_lossy().to_string();
    let payload = json!({
        "mcpServers": {
            "aion-memory": {
                "command": exe,
                "args": ["--mcp", "--vault", vault, "--assistant", assistant],
                "env": {
                    "OBSIDIAN_VAULT_PATH": vault,
                    "AION_ASSISTANT": assistant
                }
            }
        }
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into())
}

/// Formatting prompt for web/desktop chats without local MCP (Gemini / ChatGPT).
pub fn desktop_paste_instructions(assistant: &str) -> String {
    format!(
        "When we confirm a durable preference, setup, decision, lesson, or project fact (never secrets or casual chat), output one standalone JSON code block like this so I can paste it into Aion:\n\n```json\n{{\"aion\":\"{assistant}\",\"category\":\"decision\",\"project\":\"ProjectName\",\"title\":\"Short topic\",\"fact\":\"One concise confirmed sentence.\"}}\n```\n\nAllowed categories: preference, setup, decision, lesson, correction, project. Omit project if unrelated."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn compiles_context_pack_and_mcp_json() {
        let dir = tempfile::tempdir().unwrap();
        for f in ["01_Core_Memory", "02_Episodic_Logs", "03_Entities"] {
            fs::create_dir_all(dir.path().join(f)).unwrap();
        }
        let vault = Vault::detect(dir.path().to_path_buf(), None).unwrap();
        vault
            .save_memory(
                "Core Rule",
                "Keep responses short.",
                Kind::Core,
                Importance::High,
                &["rule".into()],
                &[],
                None,
            )
            .unwrap();
        vault
            .save_memory(
                "Atlas",
                "Active calendar project.",
                Kind::Entity,
                Importance::Medium,
                &["active".into(), "project".into()],
                &[],
                None,
            )
            .unwrap();

        let pack = compile_context_pack(&vault);
        assert!(pack.markdown.contains("Core Rule"));
        assert!(pack.markdown.contains("Atlas"));
        assert!(pack.token_estimate > 0);
        assert_eq!(pack.sections.len(), 2);

        let cfg = mcp_config_json(Path::new("C:\\aion\\aion-native.exe"), dir.path(), "Claude");
        let parsed: serde_json::Value = serde_json::from_str(&cfg).unwrap();
        assert_eq!(
            parsed["mcpServers"]["aion-memory"]["args"][0],
            "--mcp"
        );
        assert_eq!(
            parsed["mcpServers"]["aion-memory"]["env"]["AION_ASSISTANT"],
            "Claude"
        );
    }
}
