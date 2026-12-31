use std::collections::BTreeSet;
use std::sync::OnceLock;

use chrono::NaiveDate;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value};
use sha2::{Digest, Sha256};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Error)]
pub enum MemoryError {
    #[error("{0}")]
    Format(String),
    #[error("Vault IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error("Vault not found or invalid: {0}")]
    InvalidVault(String),
}

pub type Result<T> = std::result::Result<T, MemoryError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Core,
    Episodic,
    Entity,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Core => "core",
            Kind::Episodic => "episodic",
            Kind::Entity => "entity",
        }
    }

    pub fn starter_folder(self) -> &'static str {
        match self {
            Kind::Core => "01_Core_Memory",
            Kind::Episodic => "02_Episodic_Logs",
            Kind::Entity => "03_Entities",
        }
    }

    pub fn from_starter_folder(folder: &str) -> Option<Self> {
        match folder {
            "01_Core_Memory" => Some(Kind::Core),
            "02_Episodic_Logs" => Some(Kind::Episodic),
            "03_Entities" => Some(Kind::Entity),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Core => "Core",
            Kind::Episodic => "Session",
            Kind::Entity => "Entity",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Importance {
    Low,
    Medium,
    High,
}

impl Importance {
    pub fn as_str(self) -> &'static str {
        match self {
            Importance::Low => "low",
            Importance::Medium => "medium",
            Importance::High => "high",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultMode {
    Shared,
    Starter,
}

impl VaultMode {
    pub fn as_str(self) -> &'static str {
        match self {
            VaultMode::Shared => "shared",
            VaultMode::Starter => "starter",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VaultMode::Shared => "Shared",
            VaultMode::Starter => "Starter",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub created: NaiveDate,
    pub updated: NaiveDate,
    pub importance: Importance,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub path: String,
    pub title: String,
    pub display_title: String,
    pub metadata: Metadata,
    pub assistant: Option<String>,
    pub updated_by: Option<String>,
    pub project: Option<String>,
    /// File modification time in Unix epoch milliseconds.
    pub mtime_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub path: String,
    pub title: String,
    pub display_title: String,
    pub metadata: Metadata,
    pub assistant: Option<String>,
    pub updated_by: Option<String>,
    pub project: Option<String>,
    pub mtime_ms: i64,
    pub content: String,
    pub markdown: String,
}

impl Note {
    pub fn summary(&self) -> Summary {
        Summary {
            path: self.path.clone(),
            title: self.title.clone(),
            display_title: self.display_title.clone(),
            metadata: self.metadata.clone(),
            assistant: self.assistant.clone(),
            updated_by: self.updated_by.clone(),
            project: self.project.clone(),
            mtime_ms: self.mtime_ms,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
    pub path: String,
    pub title: String,
    pub display_title: String,
    pub metadata: Metadata,
    pub assistant: Option<String>,
    pub project: Option<String>,
    pub score: i32,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassageHit {
    pub path: String,
    pub title: String,
    pub display_title: String,
    pub line: usize,
    pub excerpt: String,
    pub score: i32,
    pub kind: Kind,
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub updated: NaiveDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryNode {
    pub path: String,
    pub title: String,
    pub kind: Kind,
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VaultCounts {
    pub core: usize,
    pub episodic: usize,
    pub entity: usize,
    pub total: usize,
}

impl VaultCounts {
    pub fn add(&mut self, kind: Kind) {
        match kind {
            Kind::Core => self.core += 1,
            Kind::Episodic => self.episodic += 1,
            Kind::Entity => self.entity += 1,
        }
        self.total += 1;
    }
}

#[derive(Debug, Clone)]
pub struct VaultSnapshot {
    pub mode: VaultMode,
    pub vault_path: String,
    pub counts: VaultCounts,
    pub summaries: Vec<Summary>,
    pub nodes: Vec<MemoryNode>,
    pub overviews: Vec<String>,
    pub assistants: Vec<(String, usize)>,
}

fn invalid_chars_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"[\x00-\x1f\x7f<>:"/\\|?*#\[\]^]"#).unwrap())
}

fn device_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³]|conin\$|conout\$)(?:\s*\.|$)")
            .unwrap()
    })
}

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[\p{L}\p{N}_-]+(?:/[\p{L}\p{N}_-]+)*$").unwrap())
}

fn id_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_-]*$").unwrap())
}

fn whitespace_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+").unwrap())
}

fn wiki_link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[\[([^|\]#]+)").unwrap())
}

pub fn is_invalid_filename(name: &str) -> bool {
    invalid_chars_re().is_match(name)
}

pub fn is_device_name(name: &str) -> bool {
    device_re().is_match(name)
}

pub fn is_valid_id(id: &str) -> bool {
    id_re().is_match(id)
}

pub fn tag_name(value: &str) -> Result<String> {
    let tag = value.trim().trim_start_matches('#').to_lowercase();
    if tag.is_empty() || tag.chars().all(|c| c.is_ascii_digit()) || !tag_re().is_match(&tag) {
        return Err(MemoryError::Format(
            "Tags must be Obsidian tags, e.g. 'project' or 'work/design'.".into(),
        ));
    }
    Ok(tag)
}

pub fn normalize_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in tags {
        if raw.trim().is_empty() {
            continue;
        }
        let t = tag_name(raw)?;
        if seen.insert(t.clone()) {
            out.push(t);
        }
    }
    Ok(out)
}

pub fn stem_for(title: &str) -> Result<String> {
    let raw: String = title.nfkc().collect();
    let raw = raw.trim();
    if raw.is_empty()
        || has_windows_drive(raw)
        || raw.starts_with('/')
        || raw.starts_with('\\')
        || raw.split(['/', '\\']).any(|part| part == "..")
        || raw.chars().any(|ch| ch == '\r' || ch == '\n' || ch == '\0')
    {
        return Err(MemoryError::Format(
            "Use a note title, not an absolute or parent path.".into(),
        ));
    }
    let replaced = invalid_chars_re().replace_all(raw, " ");
    let collapsed = whitespace_re().replace_all(&replaced, " ");
    let mut safe = collapsed.trim_matches(|c| c == ' ' || c == '.').to_string();
    if safe.is_empty() || !safe.chars().any(|c| c.is_alphanumeric()) {
        return Err(MemoryError::Format(
            "The title must contain a letter or number.".into(),
        ));
    }
    if is_device_name(&safe) {
        safe.insert(0, '_');
    }
    if safe != raw || safe.len() > 120 {
        let mut prefix = safe.as_str();
        if prefix.len() > 109 {
            let mut end = 109;
            while !prefix.is_char_boundary(end) {
                end -= 1;
            }
            prefix = &prefix[..end];
        }
        let prefix = prefix.trim_end_matches(|c| c == ' ' || c == '.');
        let digest = Sha256::digest(raw.as_bytes());
        let short_hex = hex_prefix(&digest, 10);
        safe = format!("{prefix}-{short_hex}");
    }
    Ok(safe)
}

pub fn hex_prefix(bytes: &[u8], chars: usize) -> String {
    let mut out = String::with_capacity(chars);
    for b in bytes {
        if out.len() >= chars {
            break;
        }
        out.push_str(&format!("{b:02x}"));
    }
    out.truncate(chars);
    out
}

fn has_windows_drive(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

pub fn link_target(value: &str) -> Result<String> {
    let mut v = value.trim();
    if v.starts_with("[[") && v.ends_with("]]") && v.len() >= 4 {
        v = v[2..v.len() - 2].trim();
    }
    if v.is_empty() || v.chars().any(|ch| matches!(ch, '\r' | '\n' | '\0' | '[' | ']' | '|')) {
        return Err(MemoryError::Format(
            "Links must be note names or memory paths without aliases.".into(),
        ));
    }
    let v = v.strip_suffix(".md").unwrap_or(v);
    if v.contains('/') || v.contains('\\') {
        let parts: Vec<&str> = v.split('/').collect();
        if parts.len() != 2
            || Kind::from_starter_folder(parts[0]).is_none()
            || is_invalid_filename(parts[1])
            || parts[1].trim_matches(|c| c == ' ' || c == '.') != parts[1]
            || parts[1].is_empty()
            || is_device_name(parts[1])
        {
            return Err(MemoryError::Format(
                "Use a memory path such as 03_Entities/Night Atlas.md.".into(),
            ));
        }
        return Ok(v.to_string());
    }
    stem_for(v)
}

/// Split UTF-8 Markdown (with optional BOM and CRLF) into YAML frontmatter mapping and body.
pub fn split_frontmatter(text: &str) -> Result<(Mapping, String)> {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let normalized = stripped.replace("\r\n", "\n").replace('\r', "\n");
    if !normalized.starts_with("---") {
        return Ok((Mapping::new(), normalized.trim().to_string()));
    }
    let mut lines = normalized.split_inclusive('\n');
    let first = lines.next().unwrap_or("");
    let first_trim = first.trim_end_matches('\n');
    if !first_trim.starts_with("---") || first_trim[3..].chars().any(|c| c != ' ' && c != '\t') {
        return Ok((Mapping::new(), normalized.trim().to_string()));
    }
    let mut offset = first.len();
    let mut yaml_end = None;
    let mut body_start = normalized.len();
    for line in lines {
        let line_trim = line.trim_end_matches('\n');
        if line_trim.starts_with("---") && line_trim[3..].chars().all(|c| c == ' ' || c == '\t') {
            yaml_end = Some(offset);
            body_start = offset + line.len();
            break;
        }
        offset += line.len();
    }
    let Some(end) = yaml_end else {
        return Err(MemoryError::Format("Incomplete frontmatter.".into()));
    };
    let header_str = &normalized[first.len()..end];
    let body = normalized[body_start..].trim().to_string();
    if header_str.trim().is_empty() {
        return Ok((Mapping::new(), body));
    }
    let value: Value = serde_yaml_ng::from_str(header_str)?;
    match value {
        Value::Null => Ok((Mapping::new(), body)),
        Value::Mapping(map) => {
            if !map.keys().all(|k| matches!(k, Value::String(_))) {
                return Err(MemoryError::Format(
                    "Expected a mapping of string properties.".into(),
                ));
            }
            Ok((map, body))
        }
        _ => Err(MemoryError::Format("Expected a mapping of properties.".into())),
    }
}

pub fn get_str(map: &Mapping, key: &str) -> Option<String> {
    map.get(Value::String(key.to_string())).and_then(|v| match v {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        _ => None,
    })
}

pub fn get_date(map: &Mapping, key: &str) -> Option<NaiveDate> {
    let val = map.get(Value::String(key.to_string()))?;
    match val {
        Value::String(s) => {
            let s = s.trim();
            if s.len() >= 10 {
                NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn get_tags(map: &Mapping) -> Vec<String> {
    let Some(val) = map.get(Value::String("tags".to_string())) else {
        return Vec::new();
    };
    match val {
        Value::Sequence(items) => {
            let mut out = Vec::new();
            let mut seen = BTreeSet::new();
            for item in items {
                if let Value::String(s) = item {
                    let clean = s.trim().trim_start_matches('#').to_lowercase();
                    if !clean.is_empty() && seen.insert(clean.clone()) {
                        out.push(clean);
                    }
                }
            }
            out
        }
        Value::String(s) => {
            let mut out = Vec::new();
            for part in s.split([',', ' ']) {
                let clean = part.trim().trim_start_matches('#').to_lowercase();
                if !clean.is_empty() && !out.contains(&clean) {
                    out.push(clean);
                }
            }
            out
        }
        _ => Vec::new(),
    }
}

pub fn validate_body(content: &str) -> Result<String> {
    let body = content.replace("\r\n", "\n").replace('\r', "\n").trim().to_string();
    if body.is_empty() || body.contains('\0') || body.starts_with("---\n") {
        return Err(MemoryError::Format(
            "Supply a non-empty Markdown body without YAML frontmatter.".into(),
        ));
    }
    Ok(body)
}

pub fn append_links(mut body: String, links: &[String]) -> String {
    let mut existing: BTreeSet<String> = wiki_link_re()
        .captures_iter(&body)
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_lowercase()))
        .collect();
    let mut extra = Vec::new();
    for target in links {
        if existing.insert(target.to_lowercase()) {
            extra.push(format!("- [[{target}]]"));
        }
    }
    if !extra.is_empty() {
        body.push_str("\n\n## Related\n\n");
        body.push_str(&extra.join("\n"));
    }
    body
}

pub fn encode_yaml_and_body(header: &Mapping, body: &str) -> Result<String> {
    let yaml = serde_yaml_ng::to_string(header)?;
    let yaml = yaml.trim_start_matches("---\n").trim_end();
    Ok(format!("---\n{yaml}\n---\n\n{}\n", body.trim()))
}

pub fn encode_starter_note(metadata: &Metadata, content: &str, links: &[String]) -> Result<String> {
    let body = validate_body(content)?;
    let resolved: Vec<String> = links
        .iter()
        .map(|l| link_target(l))
        .collect::<Result<Vec<_>>>()?;
    let body = append_links(body, &resolved);
    let mut header = Mapping::new();
    header.insert(Value::String("id".into()), Value::String(metadata.id.clone()));
    header.insert(
        Value::String("type".into()),
        Value::String(metadata.kind.as_str().into()),
    );
    header.insert(
        Value::String("created".into()),
        Value::String(metadata.created.format("%Y-%m-%d").to_string()),
    );
    header.insert(
        Value::String("updated".into()),
        Value::String(metadata.updated.format("%Y-%m-%d").to_string()),
    );
    header.insert(
        Value::String("importance".into()),
        Value::String(metadata.importance.as_str().into()),
    );
    header.insert(
        Value::String("tags".into()),
        Value::Sequence(
            metadata
                .tags
                .iter()
                .map(|t| Value::String(t.clone()))
                .collect(),
        ),
    );
    encode_yaml_and_body(&header, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stem_for_sanitizes_and_hashes_lossy_names() {
        assert_eq!(stem_for("Night Atlas").unwrap(), "Night Atlas");
        let sanitized = stem_for("Plan: A/B?").unwrap();
        assert!(sanitized.starts_with("Plan A B-"));
        assert_eq!(sanitized.split('-').last().unwrap().len(), 10);

        let dev = stem_for("CON").unwrap();
        assert!(dev.starts_with("_CON-"));

        assert!(stem_for("../secret").is_err());
        assert!(stem_for("C:\\Windows").is_err());
        assert!(stem_for("???").is_err());
    }

    #[test]
    fn tag_normalization() {
        assert_eq!(tag_name("#Work/Design").unwrap(), "work/design");
        assert!(tag_name("12345").is_err());
        assert!(tag_name("bad tag").is_err());
        let list = normalize_tags(&["#Foo".into(), "foo".into(), "bar/baz".into()]).unwrap();
        assert_eq!(list, vec!["foo", "bar/baz"]);
    }

    #[test]
    fn frontmatter_roundtrip_and_bom() {
        let raw = "\u{feff}---\nid: abc\ntype: core\ncreated: 2026-12-01\nupdated: 2026-12-02\nimportance: high\ntags:\n  - aion\n---\r\n\r\nHello world\r\n";
        let (map, body) = split_frontmatter(raw).unwrap();
        assert_eq!(get_str(&map, "id").as_deref(), Some("abc"));
        assert_eq!(
            get_date(&map, "created"),
            NaiveDate::from_ymd_opt(2026, 12, 1)
        );
        assert_eq!(get_tags(&map), vec!["aion"]);
        assert_eq!(body, "Hello world");
    }
}
