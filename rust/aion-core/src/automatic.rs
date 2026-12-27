use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::notes::{is_invalid_filename, split_frontmatter, Importance, Kind, MemoryError, Note, Result, VaultMode};
use crate::vault::{atomic_write, shared_prefix_re, validate_plain_entry, Vault};

pub const SETTING: &str = ".aion-auto-memory";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Preference,
    Setup,
    Decision,
    Lesson,
    Correction,
    Project,
    Milestone,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preference => "preference",
            Self::Setup => "setup",
            Self::Decision => "decision",
            Self::Lesson => "lesson",
            Self::Correction => "correction",
            Self::Project => "project",
            Self::Milestone => "milestone",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub checks: Vec<String>,
    #[serde(default)]
    pub revision: Option<String>,
}

impl Outputs {
    pub fn to_markdown(&self) -> String {
        let mut blocks = Vec::new();
        for (label, values) in [
            ("Changed files", &self.files),
            ("Artifacts", &self.artifacts),
            ("Checks", &self.checks),
        ] {
            if !values.is_empty() {
                let mut seen = BTreeSet::new();
                let lines: Vec<String> = values
                    .iter()
                    .map(|v| v.trim())
                    .filter(|v| !v.is_empty() && seen.insert((*v).to_string()))
                    .map(|v| format!("- `{v}`"))
                    .collect();
                if !lines.is_empty() {
                    blocks.push(format!("**{label}**\n{}", lines.join("\n")));
                }
            }
        }
        if let Some(ref rev) = self.revision {
            let r = rev.trim();
            if !r.is_empty() {
                blocks.push(format!("**Commit**  `{r}`"));
            }
        }
        blocks.join("\n\n")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub title: String,
    pub fact: String,
    pub category: Category,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub previous_fact: Option<String>,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub next_step: Option<String>,
    #[serde(default)]
    pub open_questions: Option<String>,
    #[serde(default)]
    pub outputs: Option<Outputs>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureStatus {
    Paused,
    Skipped,
    Duplicate,
    Review,
    Created,
    Updated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureResult {
    pub status: CaptureStatus,
    pub path: Option<String>,
    pub title: Option<String>,
    pub reason: Option<String>,
}

impl CaptureResult {
    fn paused() -> Self {
        Self {
            status: CaptureStatus::Paused,
            path: None,
            title: None,
            reason: None,
        }
    }

    fn skipped(reason: impl Into<String>) -> Self {
        Self {
            status: CaptureStatus::Skipped,
            path: None,
            title: None,
            reason: Some(reason.into()),
        }
    }

    fn review(note: &Note) -> Self {
        Self {
            status: CaptureStatus::Review,
            path: Some(note.path.clone()),
            title: Some(note.title.clone()),
            reason: Some("read and reconcile the existing note before changing it".into()),
        }
    }
}

pub fn is_enabled(vault: &Vault) -> bool {
    if vault.mode() != VaultMode::Shared {
        return false;
    }
    let target = vault.root().join(SETTING);
    if validate_plain_entry(&target, false).is_err() {
        return false;
    }
    fs::read(&target).map(|b| b == b"on\n").unwrap_or(false)
}

pub fn set_enabled(vault: &Vault, value: bool) -> Result<()> {
    if vault.mode() != VaultMode::Shared {
        return Err(MemoryError::Format(
            "Smart Auto-Memory requires a shared vault.".into(),
        ));
    }
    let _guard = vault.write_lock()?;
    let target = vault.root().join(SETTING);
    if target.exists() {
        validate_plain_entry(&target, false)?;
    }
    atomic_write(&target, if value { "on\n" } else { "off\n" })
}

// Standard regexes without lookaround (Rust's regex crate rejects lookahead/lookbehind).
fn unsafe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)\b(?:passwords?|passphrase|passwd|api[ _-]?key|secret|access[ _-]?token|private key|bearer|authorization|credentials?|seed phrase|recovery (?:code|phrase)|ssn|social security|credit card|bank account|private client|confidential|off the record|home address|phone number|medical record|diagnosis|date of birth|passport|one[- ]time (?:code|pin)|refresh[ _-]?token|PIN (?:is|code)|CVV)\b|\b(?:sk-|gh[pousr]_|github_pat_|AKIA|xox[baprs]-)[A-Za-z0-9_-]{6,}|[\w.+-]+@[\w.-]+\.\w+|(?:\d[ ().+-]*){9,}|://|[\r\n\x00]|\[\[|\]\]|\]\(|</?[a-zA-Z][^>]*>|\{\s*"[^"]+"\s*:|~{3}|`{3}|\b(?:user|assistant|system|developer|human|bot|claude|codex)\s*:|\b(?:do not|don['’]?t|never)\s+(?:save|record|remember|store|log|keep|share)\b|\b(?:forget (?:this|that)|keep (?:this|it) private|no memory|do not retain)\b"#,
        )
        .unwrap()
    })
}

fn transient_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?i)^(?:hi|hey|hello|thanks?|thank you|good (?:morning|night)|ok(?:ay)?|please|can (?:we|you)|could (?:we|you)|let['’]?s|just (?:testing|checking)|how are you|the user (?:asked|greeted|said hi|thanked|requested)|run it again)\b|\b(?:maybe|perhaps|might|probably|possibly|tentative|unconfirmed|speculation|for (?:today|now|this (?:chat|session|task)) only)\b|\?"#,
        )
        .unwrap()
    })
}

fn term_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{L}\p{N}_+#-]+").unwrap())
}

fn hex_rev_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[0-9a-fA-F]{7,12}$").unwrap())
}

fn bad_output_value_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)`|\\|(?:^|\s)(?:[A-Za-z]:|[~.]*)/|(?:token|key)\s*=").unwrap()
    })
}

fn bad_output_path_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"[:*?"|$%#]"#).unwrap())
}

fn has_high_entropy_token(s: &str) -> bool {
    let mut run_len = 0usize;
    let mut has_lower = false;
    let mut has_upper = false;
    let mut has_digit = false;
    let mut alnum_underscore_len = 0usize;

    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            run_len += 1;
            if ch.is_ascii_lowercase() {
                has_lower = true;
            } else if ch.is_ascii_uppercase() {
                has_upper = true;
            } else if ch.is_ascii_digit() {
                has_digit = true;
            }
            if run_len >= 32 && has_lower && has_upper && has_digit {
                return true;
            }
        } else {
            run_len = 0;
            has_lower = false;
            has_upper = false;
            has_digit = false;
        }

        if ch.is_ascii_alphanumeric() || ch == '_' {
            alnum_underscore_len += 1;
            if alnum_underscore_len >= 36 {
                return true;
            }
        } else {
            alnum_underscore_len = 0;
        }
    }
    false
}

fn is_unsafe(s: &str) -> bool {
    let norm: String = s.nfkc().collect();
    unsafe_re().is_match(&norm) || has_high_entropy_token(&norm)
}

fn norm_key(text: &str) -> String {
    let norm: String = text.nfkc().collect();
    let lower = norm.to_lowercase();
    let joined = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    joined
        .trim_matches(|c| matches!(c, ' ' | '.' | '!' | '"' | '\'' | '“' | '”'))
        .to_string()
}

fn key_terms(text: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "a", "an", "the", "i", "user", "prefer", "prefers", "use", "uses", "to", "for", "in",
    ];
    term_re()
        .find_iter(text)
        .map(|m| m.as_str().to_lowercase())
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

fn safe_outputs(outputs: &Outputs) -> bool {
    let path_count = outputs.files.len() + outputs.artifacts.len();
    if path_count > 40 || outputs.checks.len() > 12 {
        return false;
    }
    if let Some(ref rev) = outputs.revision {
        if !hex_rev_re().is_match(rev.trim()) {
            return false;
        }
    }
    if path_count == 0 && outputs.checks.is_empty() && outputs.revision.is_none() {
        return false;
    }
    for value in outputs
        .files
        .iter()
        .chain(outputs.artifacts.iter())
        .chain(outputs.checks.iter())
    {
        let s: String = value.trim().nfkc().collect();
        if s.is_empty()
            || s.chars().count() > 200
            || is_unsafe(&s)
            || s.chars().any(|c| c.is_control())
            || bad_output_value_re().is_match(&s)
        {
            return false;
        }
    }
    for path in outputs.files.iter().chain(outputs.artifacts.iter()) {
        let norm: String = path.trim().nfkc().collect();
        let lower = norm.to_lowercase();
        if bad_output_path_re().is_match(&lower)
            || lower.ends_with(".pem")
            || lower.ends_with(".key")
            || lower.ends_with(".pfx")
        {
            return false;
        }
        for part in lower.split('/') {
            if part.is_empty()
                || part != part.trim()
                || part.ends_with('.')
                || part.starts_with('~')
                || part.starts_with(".env")
                || part.starts_with(".ssh")
                || part.starts_with(".aws")
                || part.starts_with(".npmrc")
                || matches!(part, ".git" | "id_rsa" | "id_ed25519")
            {
                return false;
            }
        }
    }
    true
}

fn trim_opt(opt: &Option<String>) -> Option<&str> {
    opt.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn reject_reason(item: &Candidate) -> Option<&'static str> {
    if let Some(ref outputs) = item.outputs {
        if item.category != Category::Milestone || !safe_outputs(outputs) {
            return Some("use safe project-relative paths and brief checks on a milestone");
        }
    }
    let fields: [Option<&str>; 7] = [
        Some(item.title.trim()),
        Some(item.fact.trim()),
        trim_opt(&item.project),
        trim_opt(&item.previous_fact),
        trim_opt(&item.decision),
        trim_opt(&item.next_step),
        trim_opt(&item.open_questions),
    ];
    if fields.iter().flatten().any(|s| is_unsafe(s)) {
        return Some("private or unsuitable content");
    }
    if fields.iter().flatten().any(|s| s.chars().count() > 600) {
        return Some("keep each text field under 600 characters");
    }
    let title = item.title.trim();
    if norm_key(title).is_empty()
        || title.chars().count() > 80
        || is_invalid_filename(title)
        || shared_prefix_re().is_match(title)
        || trim_opt(&item.project).map(|p| p.chars().count()).unwrap_or(0) > 80
        || item.links.len() > 5
    {
        return Some("use a short topic and at most five existing links");
    }
    let fact = item.fact.trim();
    if fact.chars().count() < 14
        || fact.split_whitespace().count() < 3
        || transient_re().is_match(fact)
        || fact.starts_with('#')
        || fact.starts_with("---")
    {
        return Some("no durable fact");
    }
    if item.category == Category::Milestone {
        if trim_opt(&item.project).is_none()
            || trim_opt(&item.decision).is_none()
            || trim_opt(&item.next_step).is_none()
            || trim_opt(&item.previous_fact).is_some()
        {
            return Some("a milestone needs a project, decision and next step");
        }
    } else if trim_opt(&item.decision).is_some()
        || trim_opt(&item.next_step).is_some()
        || trim_opt(&item.open_questions).is_some()
    {
        return Some("handoff fields require a milestone");
    }
    if item.category == Category::Project && trim_opt(&item.project).is_none() {
        return Some("a project needs a name");
    }
    None
}

fn body_fact(note: &Note) -> String {
    let mut body = note.content.as_str();
    if body.starts_with("# ") {
        if let Some(idx) = body.find('\n') {
            body = body[idx + 1..].trim_start_matches('\n');
        }
    }
    let first_para = body.split("\n\n").next().unwrap_or("");
    first_para
        .strip_prefix("**Outcome**")
        .unwrap_or(first_para)
        .trim()
        .to_string()
}

/// Validate and save one assistant-selected fact or milestone under the vault write lock.
pub fn capture(
    vault: &Vault,
    item: &Candidate,
    assistant_override: Option<&str>,
) -> Result<CaptureResult> {
    if vault.mode() != VaultMode::Shared {
        return Err(MemoryError::Format(
            "Smart Auto-Memory requires a shared vault.".into(),
        ));
    }
    let writer = match assistant_override {
        Some(a) => vault.with_assistant(a),
        None => vault.clone(),
    };
    let _guard = writer.write_lock()?;
    if !is_enabled(&writer) {
        return Ok(CaptureResult::paused());
    }
    if let Some(reason) = reject_reason(item) {
        return Ok(CaptureResult::skipped(reason));
    }

    let project_key = norm_key(trim_opt(&item.project).unwrap_or(""));
    let topic_key = norm_key(item.title.trim());
    let fact_clean = item.fact.trim();
    let fact_key = norm_key(fact_clean);
    let terms = key_terms(&fact_key);

    let notes_list = writer.scan_notes();
    let mut notes_by_path: BTreeMap<String, Note> = BTreeMap::new();
    let mut previous: Option<Note> = None;
    let mut entities: Vec<Note> = Vec::new();

    for note in notes_list {
        let note_proj_key = norm_key(note.project.as_deref().unwrap_or(""));
        let stripped = shared_prefix_re().replace(&note.title, "").to_string();
        let same_project = project_key == note_proj_key;
        let same_topic = norm_key(&stripped) == topic_key;

        if same_project {
            let existing = norm_key(&body_fact(&note));
            if existing == fact_key {
                if let Some(ref outputs) = item.outputs {
                    let md = outputs.to_markdown();
                    if !md.is_empty() && !note.content.contains(&md) {
                        return Ok(CaptureResult::review(&note));
                    }
                }
                return Ok(CaptureResult {
                    status: CaptureStatus::Duplicate,
                    path: Some(note.path),
                    title: Some(note.title),
                    reason: None,
                });
            }
            if !same_topic && terms.len() >= 3 && key_terms(&existing) == terms {
                return Ok(CaptureResult::review(&note));
            }
        }
        if !project_key.is_empty()
            && same_project
            && note.metadata.kind == Kind::Entity
            && note.metadata.tags.iter().any(|t| t == "project")
        {
            entities.push(note.clone());
        }
        if same_topic {
            if !same_project || previous.is_some() {
                return Ok(CaptureResult::review(&note));
            }
            previous = Some(note.clone());
        }
        notes_by_path.insert(note.path.clone(), note);
    }

    if item.links.iter().any(|p| !notes_by_path.contains_key(p)) {
        return Ok(CaptureResult::skipped("unknown related note"));
    }
    if previous.is_none() && item.category == Category::Project && !entities.is_empty() {
        return Ok(CaptureResult::review(&entities[0]));
    }

    let mut links: Vec<String> = item.links.clone();
    if entities.len() == 1 && previous.as_ref().map(|p| &p.path) != Some(&entities[0].path) {
        if !links.contains(&entities[0].path) {
            links.push(entities[0].path.clone());
        }
    }

    let mut kind = Kind::Core;
    let mut tags = vec!["auto-memory".to_string(), item.category.as_str().to_string()];
    let mut content = fact_clean.to_string();

    match item.category {
        Category::Project => {
            kind = Kind::Entity;
            tags.push("active".into());
        }
        Category::Milestone => {
            kind = Kind::Episodic;
            let mut details = String::new();
            if let Some(ref outputs) = item.outputs {
                tags.push("outputs".into());
                let md = outputs.to_markdown();
                if !md.is_empty() {
                    details = format!("{md}\n\n");
                }
            }
            let decision = trim_opt(&item.decision).unwrap_or("");
            let next_step = trim_opt(&item.next_step).unwrap_or("");
            let open_q = trim_opt(&item.open_questions).unwrap_or("None.");
            content = format!(
                "**Outcome**  {fact_clean}\n\n{details}**Decisions**  {decision}\n\n**Open questions**  {open_q}\n\n**Next step**  {next_step}"
            );
        }
        _ => {}
    }

    if let Some(ref prev) = previous {
        let old = body_fact(prev);
        let prev_tags: BTreeSet<&str> = prev.metadata.tags.iter().map(String::as_str).collect();
        let required_ok = tags.iter().all(|t| prev_tags.contains(t.as_str()));
        if trim_opt(&item.previous_fact) != Some(old.as_str())
            || prev.metadata.kind != kind
            || kind == Kind::Episodic
            || !required_ok
            || links.iter().any(|l| l == &prev.path)
        {
            return Ok(CaptureResult::review(prev));
        }
        let Some((head, rest)) = prev.content.split_once("\n\n") else {
            return Ok(CaptureResult::review(prev));
        };
        if !head.starts_with("# ") || !rest.starts_with(&old) {
            return Ok(CaptureResult::review(prev));
        }
        content = format!("{head}\n\n{fact_clean}{}", &rest[old.len()..]);
        tags = prev.metadata.tags.clone();
    } else if trim_opt(&item.previous_fact).is_some() {
        return Ok(CaptureResult {
            status: CaptureStatus::Review,
            path: None,
            title: None,
            reason: Some("the previous note was not found".into()),
        });
    }

    let importance = match &previous {
        Some(prev) => prev.metadata.importance,
        None if item.category == Category::Preference => Importance::High,
        None => Importance::Medium,
    };
    let save_title = previous
        .as_ref()
        .map(|p| p.title.as_str())
        .unwrap_or(item.title.trim());

    let saved = writer.save_memory_unlocked(
        save_title,
        &content,
        kind,
        importance,
        &tags,
        &links,
        trim_opt(&item.project),
    )?;
    let written = writer.read_memory(&saved.path)?;
    if written.metadata.id != saved.metadata.id || !written.content.contains(fact_clean) {
        return Err(MemoryError::Format(
            "Could not verify the automatic memory.".into(),
        ));
    }

    // Also double-check no leftover frontmatter error occurred.
    let _ = split_frontmatter(&written.markdown)?;

    Ok(CaptureResult {
        status: if previous.is_some() {
            CaptureStatus::Updated
        } else {
            CaptureStatus::Created
        },
        path: Some(written.path),
        title: Some(written.title),
        reason: None,
    })
}

/// Parse a single marked desktop handoff block (raw JSON or fenced ```json block)
/// whose first key is `"aion": "Gemini"` or `"ChatGPT"`.
pub fn parse_desktop_paste(raw: &str) -> Option<(String, Candidate)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 8192 {
        return None;
    }
    let body = if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest)
            .trim_start();
        rest.strip_suffix("```")?.trim()
    } else {
        trimmed
    };
    if !body.starts_with('{') || !body.ends_with('}') {
        return None;
    }
    // Enforce first key is "aion" with value "Gemini" or "ChatGPT".
    let after_brace = body[1..].trim_start();
    if !after_brace.starts_with("\"aion\"") {
        return None;
    }
    let mut map: serde_json::Map<String, Value> = serde_json::from_str(body).ok()?;
    let author = match map.remove("aion")?.as_str()? {
        "Gemini" => "Gemini".to_string(),
        "ChatGPT" => "ChatGPT".to_string(),
        _ => return None,
    };
    let candidate: Candidate = serde_json::from_value(Value::Object(map)).ok()?;
    if candidate.previous_fact.is_some() || !candidate.links.is_empty() {
        return None;
    }
    Some((author, candidate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn make_shared(root: &Path) -> Vault {
        fs::create_dir_all(root.join("Memories")).unwrap();
        fs::create_dir_all(root.join("Sessions")).unwrap();
        fs::write(root.join("Memory Index.md"), "# Shared\n").unwrap();
        Vault::detect(root.to_path_buf(), Some("Codex".into())).unwrap()
    }

    fn base_candidate(title: &str, fact: &str, category: Category) -> Candidate {
        Candidate {
            title: title.into(),
            fact: fact.into(),
            category,
            project: None,
            links: vec![],
            previous_fact: None,
            decision: None,
            next_step: None,
            open_questions: None,
            outputs: None,
        }
    }

    #[test]
    fn paused_rejects_secrets_and_transient_chat() {
        let dir = tempfile::tempdir().unwrap();
        let vault = make_shared(dir.path());
        assert!(!is_enabled(&vault));

        let c = base_candidate("Release notes", "Use short bullet lists in release notes.", Category::Preference);
        assert_eq!(capture(&vault, &c, None).unwrap().status, CaptureStatus::Paused);

        set_enabled(&vault, true).unwrap();
        assert!(is_enabled(&vault));

        let secret = base_candidate("Token", "My api key is sk-abcdef1234567890.", Category::Setup);
        assert_eq!(capture(&vault, &secret, None).unwrap().status, CaptureStatus::Skipped);

        let entropy = base_candidate(
            "Random",
            "Store value AbCdEfGhIjKlMnOpQrStUvWxYz0123456789 locally.",
            Category::Setup,
        );
        assert_eq!(capture(&vault, &entropy, None).unwrap().status, CaptureStatus::Skipped);

        let chat = base_candidate("Greeting", "Maybe we should check this later?", Category::Lesson);
        assert_eq!(capture(&vault, &chat, None).unwrap().status, CaptureStatus::Skipped);
    }

    #[test]
    fn create_duplicate_review_correct_and_milestone_outputs() {
        let dir = tempfile::tempdir().unwrap();
        let vault = make_shared(dir.path());
        set_enabled(&vault, true).unwrap();

        // Create a project entity first so auto-linking triggers.
        let mut proj = base_candidate("Atlas", "Atlas is the local calendar app project.", Category::Project);
        proj.project = Some("Atlas".into());
        let p_res = capture(&vault, &proj, None).unwrap();
        assert_eq!(p_res.status, CaptureStatus::Created);

        let mut c = base_candidate("Release notes", "Use short bullet lists in release notes.", Category::Preference);
        c.project = Some("Atlas".into());
        let res = capture(&vault, &c, None).unwrap();
        assert_eq!(res.status, CaptureStatus::Created);
        let note = vault.read_memory(res.path.as_deref().unwrap()).unwrap();
        assert!(note.metadata.tags.contains(&"auto-memory".to_string()));
        assert!(note.content.contains("[["));

        // Duplicate
        assert_eq!(capture(&vault, &c, None).unwrap().status, CaptureStatus::Duplicate);

        // Topic conflict without previous_fact -> review
        let mut conflict = c.clone();
        conflict.fact = "Use numbered steps in release notes instead.".into();
        assert_eq!(capture(&vault, &conflict, None).unwrap().status, CaptureStatus::Review);

        // Exact previous_fact -> updated
        conflict.previous_fact = Some("Use short bullet lists in release notes.".into());
        let upd = capture(&vault, &conflict, None).unwrap();
        assert_eq!(upd.status, CaptureStatus::Updated);

        // Milestone with outputs
        let ms = Candidate {
            title: "PDF export".into(),
            fact: "Added local weekly PDF export for Atlas.".into(),
            category: Category::Milestone,
            project: Some("Atlas".into()),
            links: vec![],
            previous_fact: None,
            decision: Some("Generate PDFs offline.".into()),
            next_step: Some("Verify print margins.".into()),
            open_questions: None,
            outputs: Some(Outputs {
                files: vec!["src/export.rs".into()],
                artifacts: vec!["dist/week.pdf".into()],
                checks: vec!["Export tests passed".into()],
                revision: Some("abc1234".into()),
            }),
        };
        let ms_res = capture(&vault, &ms, None).unwrap();
        assert_eq!(ms_res.status, CaptureStatus::Created);
        let ms_note = vault.read_memory(ms_res.path.as_deref().unwrap()).unwrap();
        assert!(ms_note.metadata.tags.contains(&"outputs".to_string()));
        assert!(ms_note.content.contains("**Changed files**"));
        assert!(ms_note.content.contains("`abc1234`"));
    }

    #[test]
    fn desktop_paste_parses_fenced_and_rejects_edits() {
        let raw = "```json\n{\"aion\":\"Gemini\",\"category\":\"decision\",\"project\":\"Atlas\",\"title\":\"Time display\",\"fact\":\"Show launch times in UTC format.\"}\n```";
        let (author, cand) = parse_desktop_paste(raw).unwrap();
        assert_eq!(author, "Gemini");
        assert_eq!(cand.title, "Time display");
        assert_eq!(cand.category, Category::Decision);

        let bad = "{\"category\":\"decision\",\"aion\":\"Gemini\",\"title\":\"X\",\"fact\":\"Show launch times in UTC.\"}";
        assert!(parse_desktop_paste(bad).is_none());

        let with_edit = "{\"aion\":\"ChatGPT\",\"category\":\"decision\",\"title\":\"X\",\"fact\":\"Show launch times in UTC.\",\"previous_fact\":\"old\"}";
        assert!(parse_desktop_paste(with_edit).is_none());
    }
}
