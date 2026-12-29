use std::path::Path;

use chrono::Local;
use serde_json::json;

use crate::lens::{Filter, Index, Scope};
use crate::notes::VaultMode;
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

/// Compatibility entry point for callers without a project selector. Never
/// mix scopes or implicitly include profile, rules or recently viewed projects.
/// Native interactive exports use the user's explicit Filter and Index::preview.
pub fn compile_context_pack(vault: &Vault) -> ContextPack {
    let scope = match vault.mode() {
        VaultMode::Shared => Scope::Global,
        VaultMode::Starter => Scope::Unassigned,
    };
    let filter = Filter {
        scope,
        ..Default::default()
    };
    let index = Index::load(vault);
    let markdown = index.preview(&filter).unwrap_or_default();
    let char_count = markdown.chars().count();
    let sections = index
        .select(&filter)
        .into_iter()
        .map(|id| {
            let entry = &index.entries[id];
            PackSection {
                title: entry.note.display_title.clone(),
                count: 1,
                char_count: entry.excerpt().chars().count(),
            }
        })
        .collect();
    ContextPack {
        markdown,
        char_count,
        token_estimate: char_count.div_ceil(4),
        sections,
        updated_at: Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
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
    use crate::notes::{Importance, Kind};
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
        assert_eq!(parsed["mcpServers"]["aion-memory"]["args"][0], "--mcp");
        assert_eq!(
            parsed["mcpServers"]["aion-memory"]["env"]["AION_ASSISTANT"],
            "Claude"
        );
    }
}
