use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::notes::{MemoryNode, Note};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RelatedLinks {
    pub path: String,
    pub outgoing: Vec<String>,
    pub incoming: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelatedSuggestion {
    pub path: String,
    pub title: String,
    pub score: f32,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RelatedWithSuggestions {
    pub path: String,
    pub outgoing: Vec<String>,
    pub backlinks: Vec<String>,
    pub suggestions: Vec<RelatedSuggestion>,
}

fn fence_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*(`{3,}|~{3,})").unwrap())
}

fn reference_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?s)<!--.*?-->|%%.*?%%|`[^`\n]+`|\\\[\[|\[\[(?P<wiki>[^\[\]\n]+)\]\]|\[[^\[\]\n]*\]\(\s*(?:<(?P<angle>[^>\n]+)>|(?P<url>[^)\n]+))\)"#,
        )
        .unwrap()
    })
}

fn title_attr_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"\s+["'].*["']$"#).unwrap())
}

fn extract_targets(body: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut fence = String::new();
    for line in body.lines() {
        if !fence.is_empty() {
            let trimmed = line.trim();
            let fence_char = fence.chars().next().unwrap_or('`');
            if trimmed.starts_with(&fence) && trimmed.chars().all(|c| c == fence_char) {
                fence.clear();
            }
        } else if let Some(cap) = fence_re().captures(line) {
            fence = cap[1].to_string();
        } else {
            lines.push(line);
        }
    }
    let joined = lines.join("\n");
    let mut targets = Vec::new();
    for cap in reference_re().captures_iter(&joined) {
        if let Some(wiki) = cap.name("wiki") {
            let raw = wiki.as_str().split('|').next().unwrap_or("");
            targets.push(raw.trim_end_matches('\\').to_string());
        } else if let Some(url) = cap.name("angle").or_else(|| cap.name("url")) {
            let cleaned = title_attr_re().replace(url.as_str().trim(), "");
            let no_query = cleaned.split('?').next().unwrap_or("");
            targets.push(no_query.to_string());
        }
    }
    targets
}

fn key_for(name: &str) -> String {
    let nfc: String = name.trim().nfc().collect();
    let lower = nfc.to_lowercase();
    lower.strip_suffix(".md").unwrap_or(&lower).to_string()
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn posix_norm(path: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            p => stack.push(p),
        }
    }
    stack.join("/")
}

fn posix_dirname(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir,
        None => "",
    }
}

/// Resolve direct Obsidian wikilinks and relative Markdown links within the current snapshot.
pub fn memory_nodes(entries: &[Note], root_name: &str, excluded: &[&str]) -> Vec<MemoryNode> {
    let mut paths: BTreeMap<String, String> = BTreeMap::new();
    let mut titles: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut short: BTreeMap<String, Option<String>> = BTreeMap::new();

    for note in entries {
        paths.insert(key_for(&note.path), note.path.clone());
        let tk = key_for(&note.title);
        titles
            .entry(tk)
            .and_modify(|v| *v = None)
            .or_insert_with(|| Some(note.path.clone()));
        let sk = key_for(&note.display_title);
        short
            .entry(sk)
            .and_modify(|v| *v = None)
            .or_insert_with(|| Some(note.path.clone()));
    }
    for overview in excluded {
        titles.insert(key_for(overview), None);
    }

    let root_prefix = format!("{}/", key_for(root_name));

    let resolve = |source: &str, target: &str| -> Option<String> {
        let base = target.split('#').next().unwrap_or("");
        let decoded = percent_decode(base).replace('\\', "/");
        let mut name = key_for(&decoded);
        if name.is_empty() || name.contains(':') || name.starts_with("//") {
            return None;
        }
        if !name.contains('/') {
            return titles
                .get(&name)
                .or_else(|| short.get(&name))
                .and_then(|v| v.clone());
        }
        if name.starts_with("./") || name.starts_with("../") {
            let source_key = key_for(source);
            let dir = posix_dirname(&source_key);
            name = format!("{dir}/{name}");
        }
        let normalized = posix_norm(name.trim_start_matches('/'));
        let stripped = normalized
            .strip_prefix(&root_prefix)
            .unwrap_or(&normalized);
        paths.get(stripped).cloned()
    };

    entries
        .iter()
        .map(|note| {
            let mut links = BTreeSet::new();
            for target in extract_targets(&note.content) {
                if let Some(resolved) = resolve(&note.path, &target) {
                    if resolved != note.path {
                        links.insert(resolved);
                    }
                }
            }
            MemoryNode {
                path: note.path.clone(),
                title: if note.display_title.is_empty() {
                    note.title.clone()
                } else {
                    note.display_title.clone()
                },
                kind: note.metadata.kind,
                project: note.project.clone(),
                tags: note.metadata.tags.clone(),
                links: links.into_iter().collect(),
            }
        })
        .collect()
}

pub fn related_memories(nodes: &[MemoryNode], path: &str) -> RelatedLinks {
    let outgoing = nodes
        .iter()
        .find(|n| n.path == path)
        .map(|n| n.links.clone())
        .unwrap_or_default();
    let mut incoming: Vec<String> = nodes
        .iter()
        .filter(|n| n.path != path && n.links.iter().any(|l| l == path))
        .map(|n| n.path.clone())
        .collect();
    incoming.sort();
    RelatedLinks {
        path: path.to_string(),
        outgoing,
        incoming,
    }
}

pub fn related_with_suggestions(
    vault: &crate::vault::Vault,
    path: &str,
    limit: usize,
) -> RelatedWithSuggestions {
    let notes = vault.scan_notes();
    let excluded: Vec<&str> = if vault.mode() == crate::notes::VaultMode::Shared {
        crate::vault::OVERVIEWS.to_vec()
    } else {
        Vec::new()
    };
    let root_name = vault
        .root()
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("vault");
    let nodes = memory_nodes(&notes, root_name, &excluded);
    let links = related_memories(&nodes, path);

    let Some(source) = notes.iter().find(|n| n.path == path) else {
        return RelatedWithSuggestions {
            path: path.to_string(),
            outgoing: links.outgoing,
            backlinks: links.incoming,
            suggestions: Vec::new(),
        };
    };

    let mut known: BTreeSet<&str> = BTreeSet::new();
    known.insert(path);
    for l in &links.outgoing {
        known.insert(l.as_str());
    }
    for l in &links.incoming {
        known.insert(l.as_str());
    }

    let candidates: Vec<&Note> = notes
        .iter()
        .filter(|n| !known.contains(n.path.as_str()))
        .collect();
    let query_text = format!(
        "{} {}",
        source.display_title,
        source.content.chars().take(800).collect::<String>()
    );
    let doc_texts: Vec<String> = candidates
        .iter()
        .map(|n| {
            format!(
                "{} {}",
                n.display_title,
                n.content.chars().take(800).collect::<String>()
            )
        })
        .collect();
    let sims = crate::embeddings::similarities(&query_text, &doc_texts);
    let generic: BTreeSet<&str> = [
        "related", "project", "auto-memory", "milestone", "setup", "decision", "outputs", "high",
        "active",
    ]
    .into_iter()
    .collect();
    let src_tags: BTreeSet<&str> = source
        .metadata
        .tags
        .iter()
        .map(String::as_str)
        .filter(|t| !generic.contains(t))
        .collect();
    let src_terms = simple_terms(&query_text);

    let mut suggestions = Vec::new();
    for (i, cand) in candidates.iter().enumerate() {
        let mut score = 0.0_f32;
        let mut reasons = Vec::new();
        if let (Some(sp), Some(cp)) = (&source.project, &cand.project) {
            if sp.eq_ignore_ascii_case(cp) {
                score += 0.6;
                reasons.push("same_project".into());
            }
        }
        let shared_tags = cand
            .metadata
            .tags
            .iter()
            .filter(|t| src_tags.contains(t.as_str()))
            .count();
        if shared_tags > 0 {
            score += (0.3 * shared_tags as f32).min(0.6);
            reasons.push("shared_tags".into());
        }
        let cand_terms = simple_terms(&doc_texts[i]);
        let overlap = src_terms.intersection(&cand_terms).count();
        if overlap >= 2 {
            let denom = src_terms.union(&cand_terms).count().max(1) as f32;
            score += overlap as f32 / denom;
            reasons.push("shared_terms".into());
        }
        if let Some(sim) = sims.as_ref().and_then(|v| v.get(i).copied()) {
            if sim >= 0.4 {
                score += sim;
                reasons.push("similar_meaning".into());
            }
        }
        if !reasons.is_empty() {
            suggestions.push(RelatedSuggestion {
                path: cand.path.clone(),
                title: cand.display_title.clone(),
                score: (score * 1000.0).round() / 1000.0,
                reasons,
            });
        }
    }
    suggestions.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });
    suggestions.truncate(limit.clamp(1, 25));

    RelatedWithSuggestions {
        path: path.to_string(),
        outgoing: links.outgoing,
        backlinks: links.incoming,
        suggestions,
    }
}

fn simple_terms(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() >= 4)
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::notes::{Importance, Kind, Metadata};

    fn make_note(path: &str, title: &str, display: &str, content: &str) -> Note {
        Note {
            path: path.into(),
            title: title.into(),
            display_title: display.into(),
            metadata: Metadata {
                id: "id1".into(),
                kind: Kind::Core,
                created: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                updated: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                importance: Importance::Medium,
                tags: vec![],
            },
            assistant: None,
            updated_by: None,
            project: None,
            mtime_ms: 0,
            content: content.into(),
            markdown: content.into(),
        }
    }

    #[test]
    fn resolves_wiki_and_markdown_links_and_skips_code() {
        let a = make_note(
            "Memories/2026-12-01 - Codex - Alpha.md",
            "2026-12-01 - Codex - Alpha",
            "Alpha",
            "See [[Beta#Plan|the plan]] and [Gamma](../Memories/Gamma.md).\n```\n[[Delta]]\n```\nInline `[[Delta]]`.\n<!-- [[Delta]] -->",
        );
        let b = make_note("Memories/Beta.md", "Beta", "Beta", "Back to [[Alpha]].");
        let c = make_note("Memories/Gamma.md", "Gamma", "Gamma", "Nothing.");
        let d = make_note("Memories/Delta.md", "Delta", "Delta", "Hidden.");

        let nodes = memory_nodes(&[a, b, c, d], "AI Memory", &["Projects.md"]);
        assert_eq!(
            nodes[0].links,
            vec!["Memories/Beta.md", "Memories/Gamma.md"]
        );
        assert_eq!(nodes[1].links, vec!["Memories/2026-12-01 - Codex - Alpha.md"]);
        let rel = related_memories(&nodes, "Memories/Beta.md");
        assert_eq!(rel.incoming, vec!["Memories/2026-12-01 - Codex - Alpha.md"]);
    }
}
