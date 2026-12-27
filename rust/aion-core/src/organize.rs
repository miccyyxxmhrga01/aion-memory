use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::OnceLock;

use chrono::{DateTime, Local};
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::notes::{is_invalid_filename, Kind, Note, Result};
use crate::vault::{atomic_write, validate_plain_entry, Vault};

pub const PROJECTS_FOLDER: &str = "Aion Projects";

#[derive(Debug, Clone)]
pub struct CitedLine {
    pub path: String,
    pub title: String,
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct ProjectBrief {
    pub name: String,
    pub count: usize,
    pub latest_date: String,
    pub latest_handoff: Vec<CitedLine>,
    pub decisions: Vec<CitedLine>,
    pub supporting: Vec<CitedLine>,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TopicGroup {
    pub topic: String,
    pub count: usize,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MemoryInsights {
    pub total: usize,
    pub last_edits_by_day: BTreeMap<String, usize>,
    pub authors: Vec<(String, usize)>,
    pub tags: Vec<(String, usize)>,
    pub projects: Vec<ProjectBrief>,
    pub topics: Vec<TopicGroup>,
}

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub updated: usize,
    pub unchanged: usize,
    pub preserved_manual: usize,
    pub removed: usize,
}

fn word_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{L}][\p{L}\p{N}_-]{3,}").unwrap())
}

fn managed_file_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^.+ - [0-9a-f]{12}\.md$").unwrap())
}

fn escape_plain_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"([\\<>\[\]`|])").unwrap())
}

fn is_stop_word(w: &str) -> bool {
    const STOP: &[&str] = &[
        "about", "active", "after", "again", "also", "always", "and", "another", "around",
        "artifacts", "auto", "because", "been", "before", "being", "between", "both", "changed",
        "check", "checks", "codex", "claude", "antigravity", "could", "date", "decision",
        "decisions", "does", "done", "each", "file", "files", "first", "from", "have", "here",
        "high", "into", "just", "keep", "like", "line", "links", "list", "local", "made", "make",
        "memory", "milestone", "more", "most", "must", "need", "next", "none", "note", "notes",
        "only", "open", "other", "outcome", "outputs", "over", "path", "project", "projects",
        "questions", "related", "save", "saved", "session", "sessions", "setup", "should",
        "show", "some", "step", "such", "tags", "than", "that", "their", "them", "then", "there",
        "these", "they", "this", "time", "type", "updated", "used", "using", "very", "what",
        "when", "where", "which", "while", "will", "with", "work", "would", "your",
    ];
    STOP.contains(&w)
}

fn note_projects(note: &Note) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(ref p) = note.project {
        let trimmed = p.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
            found.push(trimmed.to_string());
        }
    }
    for tag in &note.metadata.tags {
        if let Some(rest) = tag.strip_prefix("project/") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
                found.push(trimmed.to_string());
            }
        }
    }
    found
}

fn extract_cited_lines(note: &Note) -> Vec<CitedLine> {
    let norm = note.markdown.replace("\r\n", "\n").replace('\r', "\n");
    let mut in_fm = false;
    let mut out = Vec::new();
    for (idx, line) in norm.lines().enumerate() {
        let line_no = idx + 1;
        if idx == 0 && line.trim() == "---" {
            in_fm = true;
            continue;
        }
        if in_fm {
            if line.trim() == "---" {
                in_fm = false;
            }
            continue;
        }
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("[[") || t.starts_with("- [[") {
            continue;
        }
        let clipped: String = if t.chars().count() > 200 {
            format!("{}…", t.chars().take(200).collect::<String>().trim_end())
        } else {
            t.to_string()
        };
        out.push(CitedLine {
            path: note.path.clone(),
            title: note.display_title.clone(),
            line: line_no,
            text: clipped,
        });
    }
    out
}

fn day_from_ms(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

pub fn compute_insights(
    vault: &Vault,
    project_filter: Option<&str>,
    tag_filter: Option<&str>,
) -> MemoryInsights {
    let pf = project_filter
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let tf = tag_filter
        .map(|s| s.trim().trim_start_matches('#').to_lowercase())
        .filter(|s| !s.is_empty());

    let notes: Vec<Note> = vault
        .scan_notes()
        .into_iter()
        .filter(|n| {
            if let Some(ref p) = pf {
                if !note_projects(n).iter().any(|np| np.to_lowercase() == *p) {
                    return false;
                }
            }
            if let Some(ref t) = tf {
                if !n.metadata.tags.iter().any(|nt| nt == t) {
                    return false;
                }
            }
            true
        })
        .collect();

    let mut days: BTreeMap<String, usize> = BTreeMap::new();
    let mut authors_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut tags_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut projects_map: BTreeMap<String, (String, Vec<&Note>)> = BTreeMap::new();
    let mut topics_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for note in &notes {
        let day = day_from_ms(note.mtime_ms);
        if !day.is_empty() {
            *days.entry(day).or_insert(0) += 1;
        }
        let author = note
            .assistant
            .clone()
            .unwrap_or_else(|| "Unknown".to_string());
        *authors_map.entry(author).or_insert(0) += 1;
        for tag in &note.metadata.tags {
            *tags_map.entry(tag.clone()).or_insert(0) += 1;
        }
        for pname in note_projects(note) {
            let key = pname.to_lowercase();
            projects_map
                .entry(key)
                .or_insert_with(|| (pname.clone(), Vec::new()))
                .1
                .push(note);
        }

        let mut note_words = BTreeSet::new();
        for m in word_re().find_iter(&format!("{} {}", note.display_title, note.content)) {
            let w = m.as_str().to_lowercase();
            if !is_stop_word(&w) && !w.chars().all(|c| c.is_ascii_digit()) {
                note_words.insert(w);
            }
        }
        for w in note_words {
            topics_map.entry(w).or_default().push(note.path.clone());
        }
    }

    let mut authors: Vec<(String, usize)> = authors_map.into_iter().collect();
    authors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut tags: Vec<(String, usize)> = tags_map.into_iter().collect();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut projects = Vec::new();
    for (_key, (name, group)) in projects_map {
        let count = group.len();
        let latest_date = group
            .iter()
            .map(|n| day_from_ms(n.mtime_ms))
            .max()
            .unwrap_or_default();

        let mut latest_handoff = Vec::new();
        for note in &group {
            if note.metadata.kind != Kind::Episodic {
                continue;
            }
            let cited = extract_cited_lines(note);
            let handoff_lines: Vec<CitedLine> = cited
                .into_iter()
                .filter(|c| {
                    c.text.starts_with("**Outcome**")
                        || c.text.starts_with("**Decision")
                        || c.text.starts_with("**Next step**")
                        || c.text.starts_with("**Open questions**")
                })
                .collect();
            if !handoff_lines.is_empty() {
                latest_handoff = handoff_lines;
                break;
            }
        }

        let mut decisions = Vec::new();
        let mut supporting = Vec::new();
        for note in &group {
            let lines = extract_cited_lines(note);
            if note.metadata.tags.iter().any(|t| t == "decision")
                || note.display_title.to_lowercase().contains("decision")
            {
                if let Some(first) = lines.into_iter().next() {
                    decisions.push(first);
                }
            } else if let Some(first) = lines.into_iter().next() {
                if supporting.len() < 8 {
                    supporting.push(first);
                }
            }
        }

        projects.push(ProjectBrief {
            name,
            count,
            latest_date,
            latest_handoff,
            decisions,
            supporting,
            paths: group.iter().map(|n| n.path.clone()).collect(),
        });
    }
    projects.sort_by(|a, b| b.latest_date.cmp(&a.latest_date).then_with(|| a.name.cmp(&b.name)));

    let max_freq = (notes.len() as f64 * 0.65).max(2.0).floor() as usize;
    let mut topics: Vec<TopicGroup> = topics_map
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2 && paths.len() <= max_freq)
        .map(|(topic, paths)| TopicGroup {
            count: paths.len(),
            topic,
            paths,
        })
        .collect();
    topics.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.topic.cmp(&b.topic)));
    topics.truncate(30);

    MemoryInsights {
        total: notes.len(),
        last_edits_by_day: days,
        authors,
        tags,
        projects,
        topics,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn project_filename(title: &str) -> String {
    let key = title.to_lowercase();
    let replaced: String = key
        .chars()
        .map(|c| {
            if is_invalid_filename(&c.to_string()) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut safe = collapsed.as_str();
    if safe.len() > 64 {
        let mut end = 64;
        while !safe.is_char_boundary(end) {
            end -= 1;
        }
        safe = &safe[..end];
    }
    let safe = safe.trim_matches(|c| c == ' ' || c == '.');
    let hash = sha256_hex(key.as_bytes());
    format!("Project {safe} - {}.md", &hash[..12])
}

fn stamp_line(name: &str, body: &str) -> String {
    let mut buf = Vec::with_capacity(name.len() + 1 + body.len());
    buf.extend_from_slice(name.as_bytes());
    buf.push(0);
    buf.extend_from_slice(body.as_bytes());
    format!("<!-- Aion project v1 {} -->\n", sha256_hex(&buf))
}

fn escape_plain(text: &str) -> String {
    let single = text.lines().collect::<Vec<_>>().join(" ");
    escape_plain_re().replace_all(&single, r"\$1").to_string()
}

fn render_project_markdown(brief: &ProjectBrief) -> String {
    let mut lines = vec![
        format!("# {}", escape_plain(&brief.name)),
        String::new(),
        "> Aion updates this file from the linked notes. Edit the sources to keep it in sync."
            .to_string(),
    ];

    for (heading, items) in [
        ("Latest handoff", &brief.latest_handoff),
        ("Decisions", &brief.decisions),
        ("Notes", &brief.supporting),
    ] {
        if items.is_empty() {
            continue;
        }
        lines.push(String::new());
        lines.push(format!("## {heading}"));
        lines.push(String::new());
        for c in items {
            let link_path = c.path.strip_suffix(".md").unwrap_or(&c.path);
            lines.push(format!(
                "- {} — [[{link_path}|{}]] · line {}",
                escape_plain(&c.text),
                escape_plain(&c.title),
                c.line
            ));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Sync generated cited summary files in `<vault>/Aion Projects/`.
/// Files edited by the user (stamp mismatch) are preserved untouched.
pub fn sync_project_files(vault: &Vault) -> Result<SyncReport> {
    let _guard = vault.write_lock()?;
    let insights = compute_insights(vault, None, None);
    let folder = vault.root().join(PROJECTS_FOLDER);
    let mut report = SyncReport::default();

    let desired: BTreeMap<String, &ProjectBrief> = insights
        .projects
        .iter()
        .map(|p| (project_filename(&p.name), p))
        .collect();

    if !desired.is_empty() {
        if !folder.exists() {
            fs::create_dir_all(&folder)?;
        }
        validate_plain_entry(&folder, true)?;
    } else if !folder.exists() {
        return Ok(report);
    } else {
        validate_plain_entry(&folder, true)?;
    }

    let mut all_names: BTreeSet<String> = desired.keys().cloned().collect();
    if let Ok(entries) = fs::read_dir(&folder) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if managed_file_re().is_match(name) {
                    all_names.insert(name.to_string());
                }
            }
        }
    }

    for name in all_names {
        let target = folder.join(&name);
        let original = if target.exists() {
            if validate_plain_entry(&target, false).is_err() {
                report.preserved_manual += 1;
                continue;
            }
            fs::read_to_string(&target).ok()
        } else {
            None
        };

        if let Some(ref orig) = original {
            let (first_line, prev_body) = orig.split_once('\n').unwrap_or((orig, ""));
            let expected_stamp = stamp_line(&name, prev_body);
            if format!("{first_line}\n") != expected_stamp {
                // User manually edited this file; never overwrite or delete it.
                report.preserved_manual += 1;
                continue;
            }
            if let Some(brief) = desired.get(&name) {
                let next_body = render_project_markdown(brief);
                if prev_body == next_body {
                    report.unchanged += 1;
                    continue;
                }
                let stamped = format!("{}{next_body}", stamp_line(&name, &next_body));
                atomic_write(&target, &stamped)?;
                report.updated += 1;
            } else {
                fs::remove_file(&target)?;
                report.removed += 1;
            }
        } else if let Some(brief) = desired.get(&name) {
            let next_body = render_project_markdown(brief);
            let stamped = format!("{}{next_body}", stamp_line(&name, &next_body));
            atomic_write(&target, &stamped)?;
            report.updated += 1;
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Importance;
    use std::path::Path;

    fn make_shared(root: &Path) -> Vault {
        fs::create_dir_all(root.join("Memories")).unwrap();
        fs::create_dir_all(root.join("Sessions")).unwrap();
        fs::write(root.join("Memory Index.md"), "# Shared\n").unwrap();
        Vault::detect(root.to_path_buf(), Some("Antigravity".into())).unwrap()
    }

    #[test]
    fn insights_and_project_file_edit_protection() {
        let dir = tempfile::tempdir().unwrap();
        let vault = make_shared(dir.path());

        vault
            .save_memory(
                "Startup Choice",
                "We chose native Rust with glow rendering for low memory.",
                Kind::Core,
                Importance::High,
                &["decision".into(), "rust".into()],
                &[],
                Some("Atlas"),
            )
            .unwrap();
        vault
            .save_memory(
                "Native UI milestone",
                "**Outcome**  Built the native Rust prototype window.\n\n**Decisions**  Keep OpenGL glow.\n\n**Next step**  Verify laptop RAM usage.",
                Kind::Episodic,
                Importance::Medium,
                &["milestone".into(), "rust".into()],
                &[],
                Some("Atlas"),
            )
            .unwrap();

        let insights = compute_insights(&vault, None, None);
        assert_eq!(insights.total, 2);
        assert_eq!(insights.projects.len(), 1);
        assert_eq!(insights.projects[0].name, "Atlas");
        assert!(!insights.projects[0].latest_handoff.is_empty());
        assert!(insights.topics.iter().any(|t| t.topic == "rust" || t.topic == "native"));

        let first = sync_project_files(&vault).unwrap();
        assert_eq!(first.updated, 1);

        let second = sync_project_files(&vault).unwrap();
        assert_eq!(second.unchanged, 1);
        assert_eq!(second.updated, 0);

        // Simulate user manual edit -> must be preserved untouched.
        let file = vault
            .root()
            .join(PROJECTS_FOLDER)
            .join(project_filename("Atlas"));
        fs::write(&file, "# My personal Atlas notes\nDo not touch.\n").unwrap();
        let third = sync_project_files(&vault).unwrap();
        assert_eq!(third.preserved_manual, 1);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "# My personal Atlas notes\nDo not touch.\n"
        );
    }
}
