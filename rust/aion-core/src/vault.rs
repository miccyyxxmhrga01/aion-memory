use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local, NaiveDate};
use regex::Regex;
use serde_yaml_ng::{Mapping, Value};
use uuid::Uuid;

use crate::graph::memory_nodes;
use crate::notes::{
    append_links, encode_starter_note, encode_yaml_and_body, get_date, get_str, get_tags,
    is_device_name, is_invalid_filename, is_valid_id, normalize_tags, split_frontmatter, stem_for,
    tag_name, validate_body, Hit, Importance, Kind, MemoryError, Metadata, Note,
    PassageHit, Result, Summary, VaultCounts, VaultMode, VaultSnapshot,
};

pub const ASSISTANTS: &[&str] = &["Claude", "Codex", "Antigravity", "ChatGPT", "Gemini"];
pub const WRITERS: &[&str] = &["Claude", "Codex", "Antigravity", "ChatGPT", "Gemini", "Import"];
pub const OVERVIEWS: &[&str] = &[
    "Memory Index.md",
    "Projects.md",
    "About Me.md",
    "Decisions & Lessons.md",
    "Mistakes & Corrections.md",
    "Rules & Instructions.md",
    "Session History.md",
];

pub(crate) fn shared_prefix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!(
            r"^\d{{4}}-\d\d-\d\d(?: \d{{6}})? - ({}) - ",
            WRITERS.join("|")
        ))
        .unwrap()
    })
}

fn word_split_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+").unwrap())
}

fn first_mention_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(?:when (?:did (?:i|we|you) first (?:mention|raise|discuss|talk about|write about)|was (.+?) first (?:mentioned|discussed|raised))|(?:(?:show|find) (?:me )?)?(?:the )?(?:first|earliest) mention of)\s*(.*?)\??$",
        )
        .unwrap()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskOrder {
    Relevance,
    First,
}

impl AskOrder {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::First => "first",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AskSourceHit {
    pub is_archive: bool,
    pub path: String,
    pub title: String,
    pub line: usize,
    pub excerpt: String,
    pub score: f32,
    pub kind: Option<Kind>,
    pub project: Option<String>,
    pub tags: Vec<String>,
    pub date: String,
    pub source_id: Option<String>,
    pub turn_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AskResponse {
    pub mode: &'static str,
    pub order: AskOrder,
    pub sources: Vec<AskSourceHit>,
}

pub(crate) fn validate_plain_entry(path: &Path, is_dir: bool) -> Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(MemoryError::Format(format!(
            "Symlinks are not allowed: {}",
            path.display()
        )));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(MemoryError::Format(format!(
                "Reparse points/junctions are not allowed: {}",
                path.display()
            )));
        }
    }
    let ok_type = if is_dir { meta.is_dir() } else { meta.is_file() };
    if !ok_type {
        return Err(MemoryError::Format(format!(
            "Not a plain vault {}: {}",
            if is_dir { "folder" } else { "file" },
            path.file_name().and_then(|n| n.to_str()).unwrap_or("")
        )));
    }
    Ok(meta)
}

fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn date_from_mtime(meta: &fs::Metadata) -> NaiveDate {
    let secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    DateTime::from_timestamp(secs, 0)
        .map(|dt| dt.with_timezone(&Local).date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
}

fn is_shared_dir(root: &Path) -> bool {
    root.join("Memory Index.md").is_file()
        && root.join("Memories").is_dir()
        && root.join("Sessions").is_dir()
}

fn is_starter_dir(root: &Path) -> bool {
    root.join("01_Core_Memory").is_dir()
        && root.join("02_Episodic_Logs").is_dir()
        && root.join("03_Entities").is_dir()
}

pub fn is_valid_vault(root: &Path) -> bool {
    is_shared_dir(root) || is_starter_dir(root)
}

#[derive(Clone, Debug)]
pub struct Vault {
    root: PathBuf,
    mode: VaultMode,
    assistant: String,
}

impl Vault {
    pub fn detect(root: PathBuf, assistant: Option<String>) -> Result<Self> {
        let canonical = fs::canonicalize(&root).map_err(|_| {
            MemoryError::InvalidVault(format!("Folder not found: {}", root.display()))
        })?;
        // Strip Windows verbatim prefix \\?\ for clean display & compatibility.
        let clean = strip_verbatim(canonical);
        validate_plain_entry(&clean, true)?;
        let mode = if is_shared_dir(&clean) {
            VaultMode::Shared
        } else if is_starter_dir(&clean) {
            VaultMode::Starter
        } else {
            return Err(MemoryError::InvalidVault(
                "Select a folder with Memory Index.md, Memories and Sessions, or a starter vault."
                    .into(),
            ));
        };
        let assistant = assistant
            .filter(|a| WRITERS.contains(&a.as_str()))
            .unwrap_or_else(|| "Antigravity".to_string());
        Ok(Self {
            root: clean,
            mode,
            assistant,
        })
    }

    pub fn default_path(cli_vault: Option<&str>) -> Option<PathBuf> {
        if let Some(v) = cli_vault {
            let p = PathBuf::from(v);
            if is_valid_vault(&p) {
                return Some(p);
            }
        }
        if let Ok(env_path) = std::env::var("OBSIDIAN_VAULT_PATH") {
            let p = PathBuf::from(env_path.trim());
            if !env_path.trim().is_empty() && is_valid_vault(&p) {
                return Some(p);
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let cfg = PathBuf::from(&local).join("Aion").join("vaults.json");
            if let Ok(raw) = fs::read_to_string(&cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(vp) = v.get("vault").and_then(|s| s.as_str()) {
                        let p = PathBuf::from(vp);
                        if is_valid_vault(&p) {
                            return Some(p);
                        }
                    }
                }
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let docs_vault = PathBuf::from(&profile)
                .join("OneDrive")
                .join("Documents")
                .join("Obsidian Vault")
                .join("AI Memory");
            if is_valid_vault(&docs_vault) {
                return Some(docs_vault);
            }
            let local_docs = PathBuf::from(&profile)
                .join("Documents")
                .join("Obsidian Vault")
                .join("AI Memory");
            if is_valid_vault(&local_docs) {
                return Some(local_docs);
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            let starter = cwd.join("vault");
            if is_valid_vault(&starter) {
                return Some(starter);
            }
            let parent_starter = cwd.parent().map(|p| p.join("vault"));
            if let Some(p) = parent_starter {
                if is_valid_vault(&p) {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn save_preferred_vault(path: &Path) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let dir = PathBuf::from(local).join("Aion");
            let _ = fs::create_dir_all(&dir);
            let cfg = dir.join("vaults.json");
            let mut map = serde_json::Map::new();
            if let Ok(raw) = fs::read_to_string(&cfg) {
                if let Ok(serde_json::Value::Object(existing)) = serde_json::from_str(&raw) {
                    map = existing;
                }
            }
            map.insert(
                "vault".into(),
                serde_json::Value::String(path.to_string_lossy().to_string()),
            );
            let _ = fs::write(&cfg, serde_json::to_string_pretty(&map).unwrap_or_default());
        }
    }

    /// Detect both a Shared vault (`AI Memory`) and a Starter vault (`./vault`) when available.
    pub fn detect_pair() -> (Option<PathBuf>, Option<PathBuf>) {
        let mut shared = None;
        let mut starter = None;
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let cfg = PathBuf::from(&local).join("Aion").join("vaults.json");
            if let Ok(raw) = fs::read_to_string(&cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(vp) = v.get("vault").and_then(|s| s.as_str()) {
                        let p = PathBuf::from(vp);
                        if is_shared_dir(&p) {
                            shared = Some(p);
                        } else if is_starter_dir(&p) {
                            starter = Some(p);
                        }
                    }
                    if let Some(sp) = v.get("starter").and_then(|s| s.as_str()) {
                        let p = PathBuf::from(sp);
                        if starter.is_none() && is_starter_dir(&p) {
                            starter = Some(p);
                        }
                    }
                }
            }
        }
        if shared.is_none() {
            if let Ok(profile) = std::env::var("USERPROFILE") {
                for cand in [
                    PathBuf::from(&profile)
                        .join("OneDrive")
                        .join("Documents")
                        .join("Obsidian Vault")
                        .join("AI Memory"),
                    PathBuf::from(&profile)
                        .join("Documents")
                        .join("Obsidian Vault")
                        .join("AI Memory"),
                ] {
                    if is_shared_dir(&cand) {
                        shared = Some(cand);
                        break;
                    }
                }
            }
        }
        if starter.is_none() {
            if let Ok(cwd) = std::env::current_dir() {
                for cand in [
                    cwd.join("vault"),
                    cwd.parent().map(|p| p.join("vault")).unwrap_or_default(),
                ] {
                    if is_starter_dir(&cand) {
                        starter = Some(cand);
                        break;
                    }
                }
            }
        }
        (shared, starter)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn mode(&self) -> VaultMode {
        self.mode
    }

    pub fn assistant(&self) -> &str {
        &self.assistant
    }

    pub fn with_assistant(&self, assistant: &str) -> Self {
        let mut cloned = self.clone();
        if WRITERS.contains(&assistant) {
            cloned.assistant = assistant.to_string();
        }
        cloned
    }

    fn root_name(&self) -> String {
        self.root
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("vault")
            .to_string()
    }

    pub(crate) fn write_lock(&self) -> Result<File> {
        let lock_path = self.root.join(".aion.lock");
        if lock_path.exists() {
            validate_plain_entry(&lock_path, false)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&lock_path)?;
        file.lock()?;
        Ok(file)
    }

    pub(crate) fn replace_markdown_unlocked(&self, rel: &str, new_markdown: &str) -> Result<()> {
        let (file, _, _) = self.resolve_path(rel, false)?;
        atomic_write(&file, new_markdown)
    }

    fn resolve_path(&self, rel: &str, allow_new: bool) -> Result<(PathBuf, Kind, bool)> {
        let normalized = rel.replace('\\', "/");
        if self.mode == VaultMode::Shared && OVERVIEWS.contains(&normalized.as_str()) {
            let target = self.root.join(&normalized);
            if !allow_new {
                validate_plain_entry(&target, false)?;
            }
            return Ok((target, Kind::Core, true));
        }
        let parts: Vec<&str> = normalized.split('/').collect();
        if parts.len() != 2
            || !parts[1].ends_with(".md")
            || parts[1][..parts[1].len() - 3]
                .trim_matches(|c| c == ' ' || c == '.')
                .is_empty()
            || parts[1].starts_with('.')
            || parts[1].starts_with(' ')
            || is_invalid_filename(parts[1])
            || is_device_name(parts[1])
        {
            return Err(MemoryError::Format(
                "Use a valid vault-relative Markdown path.".into(),
            ));
        }
        let kind = match self.mode {
            VaultMode::Shared => match parts[0] {
                "Memories" => Kind::Core,
                "Sessions" => Kind::Episodic,
                _ => {
                    return Err(MemoryError::Format(
                        "Use a relative memory path in Memories/ or Sessions/.".into(),
                    ))
                }
            },
            VaultMode::Starter => Kind::from_starter_folder(parts[0]).ok_or_else(|| {
                MemoryError::Format(
                    "Expected a relative memory path like 03_Entities/Night Atlas.md.".into(),
                )
            })?,
        };
        let dir = self.root.join(parts[0]);
        validate_plain_entry(&dir, true)?;
        let target = dir.join(parts[1]);
        if target.exists() {
            validate_plain_entry(&target, false)?;
        } else if !allow_new {
            return Err(MemoryError::Format(format!("Memory not found: {rel}")));
        }
        Ok((target, kind, false))
    }

    pub fn read_memory(&self, rel: &str) -> Result<Note> {
        let (file, default_kind, is_overview) = self.resolve_path(rel, false)?;
        let meta_fs = fs::metadata(&file)?;
        let raw = fs::read_to_string(&file).map_err(|e| {
            MemoryError::Format(format!("Memory must be valid UTF-8 ({rel}): {e}"))
        })?;
        let (fields, body) = split_frontmatter(&raw)?;
        let title = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let file_day = date_from_mtime(&meta_fs);
        let created = get_date(&fields, "created")
            .or_else(|| get_date(&fields, "date"))
            .unwrap_or(file_day);
        let updated = get_date(&fields, "updated")
            .unwrap_or(created)
            .max(created);
        let raw_kind = get_str(&fields, "type");
        let kind = match raw_kind.as_deref() {
            Some("core") => Kind::Core,
            Some("episodic") => Kind::Episodic,
            Some("entity") => Kind::Entity,
            _ => default_kind,
        };
        if !is_overview && self.mode == VaultMode::Shared && (kind == Kind::Episodic) != (default_kind == Kind::Episodic) {
            return Err(MemoryError::Format(format!(
                "The note type in {rel} does not match its folder."
            )));
        }
        let importance = match get_str(&fields, "importance").as_deref() {
            Some("high") => Importance::High,
            Some("low") => Importance::Low,
            _ => Importance::Medium,
        };
        let id = get_str(&fields, "id")
            .filter(|s| is_valid_id(s))
            .unwrap_or_else(|| {
                Uuid::new_v5(&Uuid::NAMESPACE_URL, format!("aion:{rel}").as_bytes()).to_string()
            });
        let tags = get_tags(&fields);
        let (display_title, assistant, updated_by, project) =
            extract_details(&title, &fields, self.mode);

        Ok(Note {
            path: rel.replace('\\', "/"),
            title,
            display_title,
            metadata: Metadata {
                id,
                kind,
                created,
                updated,
                importance,
                tags,
            },
            assistant,
            updated_by,
            project,
            mtime_ms: mtime_ms(&meta_fs),
            content: body,
            markdown: raw,
        })
    }

    pub fn scan_notes(&self) -> Vec<Note> {
        let folders: Vec<&str> = match self.mode {
            VaultMode::Shared => vec!["Memories", "Sessions"],
            VaultMode::Starter => vec!["01_Core_Memory", "02_Episodic_Logs", "03_Entities"],
        };
        let mut notes = Vec::new();
        for folder in folders {
            let dir = self.root.join(folder);
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if name.starts_with('.') {
                    continue;
                }
                let rel = format!("{folder}/{name}");
                if let Ok(note) = self.read_memory(&rel) {
                    notes.push(note);
                }
            }
        }
        notes.sort_by(|a, b| b.mtime_ms.cmp(&a.mtime_ms).then_with(|| a.path.cmp(&b.path)));
        notes
    }

    pub fn list_overviews(&self) -> Vec<String> {
        match self.mode {
            VaultMode::Shared => OVERVIEWS
                .iter()
                .filter(|name| self.root.join(name).is_file())
                .map(|s| (*s).to_string())
                .collect(),
            VaultMode::Starter => Vec::new(),
        }
    }

    pub fn snapshot(&self) -> VaultSnapshot {
        let notes = self.scan_notes();
        let mut counts = VaultCounts::default();
        let mut author_map: BTreeMap<String, usize> = BTreeMap::new();
        let mut summaries = Vec::with_capacity(notes.len());
        for note in &notes {
            counts.add(note.metadata.kind);
            if let Some(ref a) = note.assistant {
                *author_map.entry(a.clone()).or_insert(0) += 1;
            }
            summaries.push(note.summary());
        }
        let mut assistants: Vec<(String, usize)> = author_map.into_iter().collect();
        assistants.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let excluded: Vec<&str> = if self.mode == VaultMode::Shared {
            OVERVIEWS.to_vec()
        } else {
            Vec::new()
        };
        let nodes = memory_nodes(&notes, &self.root_name(), &excluded);

        VaultSnapshot {
            mode: self.mode,
            vault_path: self.root.to_string_lossy().to_string(),
            counts,
            summaries,
            nodes,
            overviews: self.list_overviews(),
            assistants,
        }
    }

    pub fn list_recent_memories(&self, limit: usize) -> Vec<Summary> {
        let cap = limit.clamp(1, 100);
        self.scan_notes()
            .into_iter()
            .take(cap)
            .map(|n| n.summary())
            .collect()
    }

    pub fn search_memories(
        &self,
        query: &str,
        kind: Option<Kind>,
        tag: Option<&str>,
    ) -> Result<Vec<Hit>> {
        self.search_scoped(query, kind, tag, None)
    }

    pub(crate) fn scoped_notes<'a>(
        &self,
        project: Option<&'a str>,
    ) -> impl Iterator<Item = Note> + 'a {
        self.scan_notes().into_iter().filter_map(move |note| match project {
            Some(project) => crate::lens::project_note(note, project),
            None => Some(note),
        })
    }

    pub fn search_scoped(
        &self,
        query: &str,
        kind: Option<Kind>,
        tag: Option<&str>,
        project: Option<&str>,
    ) -> Result<Vec<Hit>> {
        let q = query.trim().to_lowercase();
        let terms: Vec<&str> = word_split_re()
            .split(&q)
            .filter(|t| !t.is_empty())
            .collect();
        let wanted_tag = match tag {
            Some(t) if !t.trim().is_empty() => Some(tag_name(t)?),
            _ => None,
        };
        let mut hits = Vec::new();
        for note in self.scoped_notes(project) {
            if let Some(k) = kind {
                if note.metadata.kind != k {
                    continue;
                }
            }
            if let Some(ref wt) = wanted_tag {
                if !note.metadata.tags.iter().any(|t| t == wt) {
                    continue;
                }
            }
            if let Some((score, snippet)) = rank_note(&note, &q, &terms) {
                hits.push(Hit {
                    path: note.path,
                    title: note.title,
                    display_title: note.display_title,
                    metadata: note.metadata,
                    assistant: note.assistant,
                    project: note.project,
                    score,
                    snippet,
                });
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.metadata.updated.cmp(&a.metadata.updated)));
        Ok(hits)
    }

    /// Hybrid passage search using keyword matching plus optional offline Potion-8M embeddings.
    /// Can also blend archived Sources results when `include_archive` is true.
    pub fn ask_aion_hybrid(
        &self,
        query: &str,
        project: Option<&str>,
        tag: Option<&str>,
        limit: usize,
        include_archive: bool,
        force_first: bool,
    ) -> Result<AskResponse> {
        self.rank_passages(
            query,
            limit,
            include_archive && project.is_none(),
            force_first,
            || {
                let wanted_tag = match tag {
                    Some(t) if !t.trim().is_empty() => Some(tag_name(t)?),
                    _ => None,
                };
                Ok(self
                    .scoped_notes(project)
                    .filter(|note| {
                        wanted_tag
                            .as_ref()
                            .is_none_or(|t| note.metadata.tags.contains(t))
                    })
                    .collect())
            },
        )
    }

    /// Rank only current, explicitly visible Lens paths. Neither archived
    /// sources nor hidden notes participate in scoring or local embeddings.
    pub fn ask_aion_selected(
        &self,
        query: &str,
        filter: &crate::lens::Filter,
        paths: &BTreeSet<String>,
        limit: usize,
    ) -> Result<AskResponse> {
        self.rank_passages(query, limit, false, false, || {
            if paths.is_empty() {
                return Ok(Vec::new());
            }
            Ok(crate::lens::Index::load(self).passages(filter, paths))
        })
    }

    fn rank_passages(
        &self,
        query: &str,
        limit: usize,
        include_archive: bool,
        force_first: bool,
        candidates: impl FnOnce() -> Result<Vec<Note>>,
    ) -> Result<AskResponse> {
        let trimmed_q = query.trim();
        let (detected_order, effective_query) =
            if let Some(cap) = first_mention_re().captures(trimmed_q) {
                let captured = cap
                    .get(1)
                    .or_else(|| cap.get(2))
                    .map(|m| m.as_str().trim())
                    .filter(|s| !s.is_empty());
                if let Some(sub) = captured {
                    (AskOrder::First, sub.to_string())
                } else {
                    (AskOrder::Relevance, trimmed_q.to_string())
                }
            } else {
                (AskOrder::Relevance, trimmed_q.to_string())
            };
        let order = if force_first {
            AskOrder::First
        } else {
            detected_order
        };
        let q = effective_query.to_lowercase();
        let terms: Vec<String> = word_split_re()
            .split(&q)
            .filter(|t| t.len() >= 2)
            .map(|t| t.to_string())
            .collect();
        if terms.is_empty() && q.is_empty() {
            return Ok(AskResponse {
                mode: "keyword",
                order,
                sources: Vec::new(),
            });
        }
        let notes = candidates()?;

        // Collect best keyword line per note.
        struct CandidateLine {
            note_idx: usize,
            line: usize,
            kw_score: f32,
            excerpt: String,
        }
        let mut cands = Vec::with_capacity(notes.len());
        let mut embed_docs = Vec::with_capacity(notes.len());
        for (idx, note) in notes.iter().enumerate() {
            let title_lower = note.display_title.to_lowercase();
            let norm_md = note.markdown.replace("\r\n", "\n").replace('\r', "\n");
            let mut best_line = 1usize;
            let mut best_score = 0.0_f32;
            let mut best_excerpt = String::new();
            let mut first_body_line = String::new();
            let mut in_fm = false;

            for (li, raw_line) in norm_md.lines().enumerate() {
                let line_no = li + 1;
                if li == 0 && raw_line.trim() == "---" {
                    in_fm = true;
                    continue;
                }
                if in_fm {
                    if raw_line.trim() == "---" {
                        in_fm = false;
                    }
                    continue;
                }
                let t = raw_line.trim();
                if t.is_empty() {
                    continue;
                }
                if first_body_line.is_empty() {
                    first_body_line = t.to_string();
                    best_line = line_no;
                }
                let lower = t.to_lowercase();
                let mut score = 0.0_f32;
                for term in &terms {
                    if lower.contains(term.as_str()) {
                        score += 10.0;
                    }
                    if title_lower.contains(term.as_str()) {
                        score += 4.0;
                    }
                }
                if !q.is_empty() && lower.contains(&q) {
                    score += 20.0;
                }
                if score > best_score {
                    best_score = score;
                    best_line = line_no;
                    best_excerpt = clip_excerpt(t, &q, &terms);
                }
            }
            if best_excerpt.is_empty() {
                best_excerpt = clip_excerpt(&first_body_line, &q, &terms);
            }
            let doc_text = format!(
                "{} {}",
                note.display_title,
                best_excerpt.chars().take(600).collect::<String>()
            );
            embed_docs.push(doc_text);
            cands.push(CandidateLine {
                note_idx: idx,
                line: best_line,
                kw_score: best_score,
                excerpt: best_excerpt,
            });
        }

        let sem_scores = crate::embeddings::similarities(&effective_query, &embed_docs);
        let mode = if sem_scores.is_some() {
            "hybrid"
        } else {
            "keyword"
        };

        let mut hits: Vec<AskSourceHit> = Vec::new();
        for (i, c) in cands.iter().enumerate() {
            let sem = sem_scores
                .as_ref()
                .and_then(|v| v.get(i).copied())
                .unwrap_or(0.0);
            let total_score = c.kw_score + (sem.max(0.0) * 28.0);
            if c.kw_score <= 0.0 && sem < 0.34 {
                continue;
            }
            let note = &notes[c.note_idx];
            hits.push(AskSourceHit {
                is_archive: false,
                path: note.path.clone(),
                title: note.display_title.clone(),
                line: c.line,
                excerpt: c.excerpt.clone(),
                score: total_score,
                kind: Some(note.metadata.kind),
                project: note.project.clone(),
                tags: note.metadata.tags.clone(),
                date: note.metadata.updated.to_string(),
                source_id: None,
                turn_id: None,
            });
        }

        if include_archive {
            if let Ok(archive_hits) = crate::sources::search(self, &effective_query, None, limit) {
                for ah in archive_hits {
                    let date_part = ah
                        .created
                        .split('T')
                        .next()
                        .unwrap_or(&ah.created)
                        .to_string();
                    hits.push(AskSourceHit {
                        is_archive: true,
                        path: format!("source:{}", ah.id),
                        title: format!("Original · {}", ah.title),
                        line: ah.line,
                        excerpt: ah.snippet,
                        score: 12.0,
                        kind: None,
                        project: Some(ah.source),
                        tags: vec!["source".into(), ah.role],
                        date: date_part,
                        source_id: Some(ah.id),
                        turn_id: Some(ah.turn),
                    });
                }
            }
        }

        match order {
            AskOrder::Relevance => {
                hits.sort_by(|a, b| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.date.cmp(&a.date))
                });
            }
            AskOrder::First => {
                hits.sort_by(|a, b| a.date.cmp(&b.date));
            }
        }
        hits.truncate(limit.clamp(1, 50));
        Ok(AskResponse {
            mode,
            order,
            sources: hits,
        })
    }

    /// Passage-level keyword search returning quoted lines with 1-based Markdown line numbers.
    /// Automatically detects earliest-mention queries like "When did I first mention Atlas?".
    pub fn ask_aion(
        &self,
        query: &str,
        project: Option<&str>,
        tag: Option<&str>,
        limit: usize,
    ) -> Result<Vec<PassageHit>> {
        Ok(self.ask_aion_ordered(query, project, tag, limit)?.1)
    }

    pub fn ask_aion_ordered(
        &self,
        query: &str,
        project: Option<&str>,
        tag: Option<&str>,
        limit: usize,
    ) -> Result<(AskOrder, Vec<PassageHit>)> {
        let trimmed_q = query.trim();
        let (order, effective_query) = if let Some(cap) = first_mention_re().captures(trimmed_q) {
            let captured = cap
                .get(1)
                .or_else(|| cap.get(2))
                .map(|m| m.as_str().trim())
                .filter(|s| !s.is_empty());
            if let Some(sub) = captured {
                (AskOrder::First, sub.to_string())
            } else {
                (AskOrder::Relevance, trimmed_q.to_string())
            }
        } else {
            (AskOrder::Relevance, trimmed_q.to_string())
        };
        let q = effective_query.to_lowercase();
        let terms: Vec<String> = word_split_re()
            .split(&q)
            .filter(|t| t.len() >= 2)
            .map(|t| t.to_string())
            .collect();
        if terms.is_empty() && q.is_empty() {
            return Ok((order, Vec::new()));
        }
        let wanted_tag = match tag {
            Some(t) if !t.trim().is_empty() => Some(tag_name(t)?),
            _ => None,
        };
        let mut results: Vec<(i64, PassageHit)> = Vec::new();
        for note in self.scoped_notes(project) {
            if let Some(ref wt) = wanted_tag {
                if !note.metadata.tags.iter().any(|t| t == wt) {
                    continue;
                }
            }

            let title_lower = note.display_title.to_lowercase();
            let norm_md = note.markdown.replace("\r\n", "\n").replace('\r', "\n");
            let mut best_line = 1usize;
            let mut best_score = 0i32;
            let mut best_excerpt = String::new();
            let mut in_fm = false;

            for (idx, raw_line) in norm_md.lines().enumerate() {
                let line_no = idx + 1;
                if idx == 0 && raw_line.trim() == "---" {
                    in_fm = true;
                    continue;
                }
                if in_fm {
                    if raw_line.trim() == "---" {
                        in_fm = false;
                    }
                    continue;
                }
                let trimmed = raw_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let lower = trimmed.to_lowercase();
                let mut score = 0i32;
                for term in &terms {
                    if lower.contains(term.as_str()) {
                        score += 10;
                    }
                    if title_lower.contains(term.as_str()) {
                        score += 4;
                    }
                }
                if !q.is_empty() && lower.contains(&q) {
                    score += 20;
                }
                if score > best_score {
                    best_score = score;
                    best_line = line_no;
                    best_excerpt = clip_excerpt(trimmed, &q, &terms);
                }
            }

            if best_score > 0 {
                results.push((
                    note.mtime_ms,
                    PassageHit {
                        path: note.path,
                        title: note.title,
                        display_title: note.display_title,
                        line: best_line,
                        excerpt: best_excerpt,
                        score: best_score,
                        kind: note.metadata.kind,
                        project: note.project,
                        tags: note.metadata.tags,
                        updated: note.metadata.updated,
                    },
                ));
            }
        }
        match order {
            AskOrder::Relevance => {
                results.sort_by(|a, b| {
                    b.1.score
                        .cmp(&a.1.score)
                        .then_with(|| b.1.updated.cmp(&a.1.updated))
                });
            }
            AskOrder::First => {
                results.sort_by(|a, b| a.1.updated.cmp(&b.1.updated).then_with(|| a.0.cmp(&b.0)));
            }
        }
        results.truncate(limit.clamp(1, 50));
        Ok((order, results.into_iter().map(|(_, hit)| hit).collect()))
    }

    pub fn save_memory(
        &self,
        title: &str,
        content: &str,
        kind: Kind,
        importance: Importance,
        tags: &[String],
        links: &[String],
        project: Option<&str>,
    ) -> Result<Summary> {
        let _guard = self.write_lock()?;
        self.save_memory_unlocked(title, content, kind, importance, tags, links, project)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn save_memory_unlocked(
        &self,
        title: &str,
        content: &str,
        kind: Kind,
        importance: Importance,
        tags: &[String],
        links: &[String],
        project: Option<&str>,
    ) -> Result<Summary> {
        let mut clean_tags = normalize_tags(tags)?;
        let now = Local::now();
        let today = now.date_naive();

        match self.mode {
            VaultMode::Starter => {
                let stem = stem_for(title)?;
                let folder = kind.starter_folder();
                let rel = format!("{folder}/{stem}.md");
                let (file, _, _) = self.resolve_path(&rel, true)?;
                let previous = if file.exists() {
                    Some(self.read_memory(&rel)?)
                } else {
                    None
                };
                let mut header = save_header(previous.as_ref(), project, &mut clean_tags)?;
                let meta = Metadata {
                    id: previous
                        .as_ref()
                        .map(|p| p.metadata.id.clone())
                        .unwrap_or_else(|| Uuid::new_v4().to_string()),
                    kind,
                    created: previous.as_ref().map(|p| p.metadata.created).unwrap_or(today),
                    updated: today,
                    importance,
                    tags: clean_tags,
                };
                // Reuse the starter encoder's validation and link handling. Only
                // replace its managed fields; keep status, scope and other YAML.
                let encoded = encode_starter_note(&meta, content, links)?;
                let (managed, body) = split_frontmatter(&encoded)?;
                for (key, value) in managed {
                    header.insert(key, value);
                }
                let text = encode_yaml_and_body(&header, &body)?;
                if let Some(ref prev) = previous {
                    if prev.markdown != text {
                        crate::history::before_replace(self, prev, text.len())?;
                    }
                }
                atomic_write(&file, &text)?;
                let note = self.read_memory(&rel)?;
                Ok(note.summary())
            }
            VaultMode::Shared => {
                let folder_name = if kind == Kind::Episodic {
                    "Sessions"
                } else {
                    "Memories"
                };
                let dir = self.root.join(folder_name);
                validate_plain_entry(&dir, true)?;
                let stripped = shared_prefix_re().replace(title.trim(), "").to_string();
                let topic = stem_for(&stripped)?;

                let mut existing_match: Option<PathBuf> = None;
                if let Ok(entries) = fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.extension().and_then(|e| e.to_str()) != Some("md") {
                            continue;
                        }
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                        if stem.eq_ignore_ascii_case(title.trim()) {
                            existing_match = Some(p);
                            break;
                        }
                        let s_topic = shared_prefix_re().replace(stem, "");
                        if s_topic.eq_ignore_ascii_case(&topic)
                            && (kind != Kind::Episodic
                                || stem.starts_with(&format!(
                                    "{} - {} - ",
                                    today.format("%Y-%m-%d"),
                                    self.assistant
                                )))
                        {
                            existing_match = Some(p);
                            break;
                        }
                    }
                }
                let stamp = if kind == Kind::Episodic {
                    now.format("%Y-%m-%d").to_string()
                } else {
                    now.format("%Y-%m-%d %H%M%S").to_string()
                };
                let stem = existing_match
                    .as_ref()
                    .and_then(|p| p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()))
                    .unwrap_or_else(|| format!("{stamp} - {} - {topic}", self.assistant));
                let rel = format!("{folder_name}/{stem}.md");
                let (file, _, _) = self.resolve_path(&rel, true)?;
                let previous = if file.exists() {
                    Some(self.read_memory(&rel)?)
                } else {
                    None
                };
                let mut header = save_header(previous.as_ref(), project, &mut clean_tags)?;
                let id = previous
                    .as_ref()
                    .map(|p| p.metadata.id.clone())
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                let created = previous.as_ref().map(|p| p.metadata.created).unwrap_or(today);

                header.insert(Value::String("id".into()), Value::String(id));
                header.insert(
                    Value::String("type".into()),
                    Value::String(kind.as_str().into()),
                );
                header.insert(
                    Value::String("created".into()),
                    Value::String(created.format("%Y-%m-%d").to_string()),
                );
                header.insert(
                    Value::String("updated".into()),
                    Value::String(today.format("%Y-%m-%d").to_string()),
                );
                header
                    .entry(Value::String("date".into()))
                    .or_insert_with(|| Value::String(created.format("%Y-%m-%d").to_string()));
                header.insert(
                    Value::String("importance".into()),
                    Value::String(importance.as_str().into()),
                );
                header.insert(
                    Value::String("tags".into()),
                    Value::Sequence(clean_tags.iter().map(|t| Value::String(t.clone())).collect()),
                );
                let orig_assistant = get_str(&header, "assistant")
                    .unwrap_or_else(|| self.assistant.clone());
                header.insert(
                    Value::String("assistant".into()),
                    Value::String(orig_assistant.clone()),
                );
                if orig_assistant != self.assistant || header.contains_key(Value::String("updated_by".into())) {
                    header.insert(
                        Value::String("updated_by".into()),
                        Value::String(self.assistant.clone()),
                    );
                }

                let mut body = validate_body(content)?;
                if !body.starts_with("# ") {
                    body = format!("# {topic}\n\n{body}");
                }
                let link_targets: Vec<String> = links
                    .iter()
                    .map(|l| {
                        l.trim()
                            .trim_start_matches("[[")
                            .trim_end_matches("]]")
                            .trim_end_matches(".md")
                            .to_string()
                    })
                    .filter(|l| !l.is_empty())
                    .collect();
                body = append_links(body, &link_targets);
                let text = encode_yaml_and_body(&header, &body)?;
                if let Some(ref prev) = previous {
                    if prev.markdown != text {
                        crate::history::before_replace(self, prev, text.len())?;
                    }
                }
                atomic_write(&file, &text)?;
                let note = self.read_memory(&rel)?;
                Ok(note.summary())
            }
        }
    }

    /// Update an existing note or overview file in place while preserving frontmatter properties.
    pub fn update_note_body(&self, rel: &str, new_body: &str) -> Result<Note> {
        let _guard = self.write_lock()?;
        let (file, _, is_overview) = self.resolve_path(rel, false)?;
        let raw = fs::read_to_string(&file)?;
        if is_overview {
            let trimmed = new_body.replace("\r\n", "\n").replace('\r', "\n");
            let final_text = if trimmed.ends_with('\n') {
                trimmed
            } else {
                format!("{trimmed}\n")
            };
            atomic_write(&file, &final_text)?;
            return self.read_memory(rel);
        }
        let previous = self.read_memory(rel)?;
        let (mut header, _) = split_frontmatter(&raw)?;
        let body = validate_body(new_body)?;
        let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
        header.insert(Value::String("updated".into()), Value::String(today));
        if self.mode == VaultMode::Shared {
            if let Some(orig) = get_str(&header, "assistant") {
                if orig != self.assistant {
                    header.insert(
                        Value::String("updated_by".into()),
                        Value::String(self.assistant.clone()),
                    );
                }
            }
        }
        let text = encode_yaml_and_body(&header, &body)?;
        if previous.markdown != text {
            crate::history::before_replace(self, &previous, text.len())?;
        }
        atomic_write(&file, &text)?;
        self.read_memory(rel)
    }

    /// Update an existing note's raw markdown directly (used by Profile/Overview editor).
    pub fn save_raw_overview(&self, rel: &str, raw_markdown: &str) -> Result<()> {
        let _guard = self.write_lock()?;
        let (file, _, is_overview) = self.resolve_path(rel, false)?;
        if !is_overview {
            return Err(MemoryError::Format("Not an overview document.".into()));
        }
        let text = raw_markdown.replace("\r\n", "\n").replace('\r', "\n");
        let final_text = if text.ends_with('\n') {
            text
        } else {
            format!("{text}\n")
        };
        atomic_write(&file, &final_text)
    }
}

// Title matching is not authority to move a note between projects. Direct
// saves and automatic captures both pass through this guard under the write lock.
fn save_header(
    previous: Option<&Note>,
    project: Option<&str>,
    tags: &mut Vec<String>,
) -> Result<Mapping> {
    let conflict = || {
        MemoryError::Format(
        "Conflicting project or scope for this title. Review the original or use a distinct title.".into(),
    )
    };
    let project = project.map(str::trim).filter(|p| !p.is_empty());
    let mut header = Mapping::new();
    let mut prior = None;
    if let Some(note) = previous {
        header = split_frontmatter(&note.markdown)?.0;
        if header.contains_key("project") && note.project.is_none() {
            return Err(conflict());
        }
        prior = note.project.as_deref().map(str::to_lowercase);
        for tag in &note.metadata.tags {
            if let Some(p) = tag.strip_prefix("project/") {
                if prior.as_ref().is_some_and(|name| name != p) {
                    return Err(conflict());
                }
                prior = Some(p.to_owned());
            }
            // Omitting tags on a body update must not implicitly reactivate
            // a retired note or drop a tag-only project assignment.
            let key = tag.split('/').next().unwrap_or("");
            if (tag.starts_with("project/")
                || matches!(key, "global" | "scope" | "status" | "provenance" | "confidence" | "origin" | "source")
                || crate::lens::withheld_marker(key))
                && !tags.contains(tag)
            {
                tags.push(tag.clone());
            }
        }
    }
    let mut requested = project.map(str::to_lowercase);
    for p in tags.iter().filter_map(|tag| tag.strip_prefix("project/")) {
        if p.is_empty() || requested.as_ref().is_some_and(|name| name != p) {
            return Err(conflict());
        }
        requested = Some(p.to_owned());
    }
    if previous.is_some() && requested.is_some() && requested != prior {
        return Err(conflict());
    }
    let global = tags
        .iter()
        .any(|t| matches!(t.as_str(), "scope/global" | "scope/user" | "global"));
    if (prior.is_some() || requested.is_some())
        && (global || get_str(&header, "scope").is_some_and(|s| !s.eq_ignore_ascii_case("project")))
    {
        return Err(conflict());
    }
    if let Some(name) = project {
        header
            .entry(Value::String("project".into()))
            .or_insert_with(|| Value::String(name.to_owned()));
    }
    Ok(header)
}

fn extract_details(
    title: &str,
    fields: &Mapping,
    mode: VaultMode,
) -> (String, Option<String>, Option<String>, Option<String>) {
    let mut assistant = get_str(fields, "assistant");
    if assistant.is_none() && mode == VaultMode::Shared {
        if let Some(cap) = shared_prefix_re().captures(title) {
            assistant = cap.get(1).map(|m| m.as_str().to_string());
        }
    }
    let updated_by = get_str(fields, "updated_by");
    let project = get_str(fields, "project");
    let display_title = if mode == VaultMode::Shared {
        shared_prefix_re().replace(title, "").to_string()
    } else {
        title.to_string()
    };
    (display_title, assistant, updated_by, project)
}

fn rank_note(note: &Note, query: &str, terms: &[&str]) -> Option<(i32, String)> {
    let title = note.title.to_lowercase();
    let display = note.display_title.to_lowercase();
    let tags: BTreeSet<&str> = note.metadata.tags.iter().map(|s| s.as_str()).collect();
    let md = note.markdown.to_lowercase();
    let project = note.project.as_deref().unwrap_or_default().to_lowercase();
    let assistant = note.assistant.as_deref().unwrap_or_default().to_lowercase();
    let body = note.content.to_lowercase();
    let mut score = 0i32;

    for term in terms {
        let in_title = title.contains(term) || display.contains(term);
        let in_tags = tags.iter().any(|t| t.contains(term));
        if !in_title && !md.contains(term) && !in_tags && !project.contains(term) && !assistant.contains(term) {
            return None;
        }
        if in_title {
            score += 12;
        }
        if in_tags {
            score += 8;
        }
        let body_hits = body.matches(term).count().min(6) as i32;
        score += body_hits + 1;
    }
    if !query.is_empty() {
        if query == title || query == display {
            score += 30;
        }
        if title.contains(query) || display.contains(query) {
            score += 8;
        }
        if body.contains(query) {
            score += 5;
        }
    }
    let snippet = clip_excerpt(
        &word_split_re()
            .replace_all(&note.content, " ")
            .trim()
            .to_string(),
        query,
        &terms.iter().map(|t| (*t).to_string()).collect::<Vec<_>>(),
    );
    Some((score, snippet))
}

fn clip_excerpt(text: &str, query: &str, terms: &[String]) -> String {
    if text.is_empty() {
        return String::new();
    }
    let folded = text.to_lowercase();
    let mut byte_idx = if !query.is_empty() {
        folded.find(query)
    } else {
        None
    };
    if byte_idx.is_none() {
        byte_idx = terms
            .iter()
            .filter_map(|t| folded.find(t.as_str()))
            .min();
    }
    let chars: Vec<char> = text.chars().collect();
    let char_idx = byte_idx
        .map(|bi| folded[..bi.min(folded.len())].chars().count())
        .unwrap_or(0);
    let start = char_idx.saturating_sub(65);
    let end = (start + 210).min(chars.len());
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    let slice: String = chars[start..end].iter().collect();
    out.push_str(slice.trim());
    if end < chars.len() {
        out.push('…');
    }
    out
}

pub(crate) fn atomic_write(target: &Path, content: &str) -> Result<()> {
    let dir = target.parent().ok_or_else(|| {
        MemoryError::Format("Target file has no parent directory.".into())
    })?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_name = format!(".aion-tmp-{}-{nanos}.md", std::process::id());
    let temp_path = dir.join(temp_name);
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }
    if let Err(err) = fs::rename(&temp_path, target) {
        let _ = fs::remove_file(&temp_path);
        return Err(err.into());
    }
    Ok(())
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        if rest.starts_with("UNC\\") {
            return PathBuf::from(format!(r"\\{}", &rest[4..]));
        }
        return PathBuf::from(rest);
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_starter(root: &Path) {
        for folder in ["01_Core_Memory", "02_Episodic_Logs", "03_Entities"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
    }

    fn create_shared(root: &Path) {
        fs::create_dir_all(root.join("Memories")).unwrap();
        fs::create_dir_all(root.join("Sessions")).unwrap();
        fs::write(root.join("Memory Index.md"), "# Shared memory\n").unwrap();
    }

    #[test]
    fn starter_save_overwrite_search_and_ask() {
        let dir = tempfile::tempdir().unwrap();
        create_starter(dir.path());
        let vault = Vault::detect(dir.path().to_path_buf(), None).unwrap();

        let saved = vault
            .save_memory(
                "Startup Decision",
                "We decided to build Aion in native Rust for low RAM.",
                Kind::Core,
                Importance::High,
                &["decision".into(), "rust".into()],
                &[],
                None,
            )
            .unwrap();
        assert_eq!(saved.path, "01_Core_Memory/Startup Decision.md");

        // Overwrite existing file atomically on Windows.
        let updated = vault
            .save_memory(
                "Startup Decision",
                "Line one.\nWe switched to native Rust and glow.",
                Kind::Core,
                Importance::High,
                &["decision".into()],
                &[],
                None,
            )
            .unwrap();
        assert_eq!(updated.metadata.id, saved.metadata.id);

        let hits = vault
            .search_memories("glow", Some(Kind::Core), Some("decision"))
            .unwrap();
        assert_eq!(hits.len(), 1);

        let passages = vault.ask_aion("native Rust", None, None, 5).unwrap();
        assert_eq!(passages.len(), 1);
        assert!(passages[0].excerpt.contains("native Rust"));
        assert!(passages[0].line > 7);
    }

    #[test]
    fn starter_saves_project_and_preserves_lifecycle_metadata() {
        let dir = tempfile::tempdir().unwrap();
        create_starter(dir.path());
        let vault = Vault::detect(dir.path().to_owned(), None).unwrap();
        let save = |body, project| {
            vault.save_memory(
                "Print plan",
                body,
                Kind::Core,
                Importance::High,
                &[],
                &[],
                project,
            )
        };
        let first = save("Original", Some("Atlas")).unwrap();
        assert_eq!(first.project.as_deref(), Some("Atlas"));
        let path = dir.path().join(&first.path);
        let markdown = fs::read_to_string(&path).unwrap().replacen(
            "---\n",
            "---\nscope: project\nstatus: superseded\nsuperseded_by: Newer\ncustom: keep\n",
            1,
        );
        fs::write(&path, markdown).unwrap();
        let updated = save("Revised", None).unwrap();
        assert_eq!(updated.metadata.id, first.metadata.id);
        assert_eq!(updated.project, first.project);
        let note = vault.read_memory(&updated.path).unwrap();
        let (fields, body) = split_frontmatter(&note.markdown).unwrap();
        assert_eq!(body, "Revised");
        assert_eq!(get_str(&fields, "scope").as_deref(), Some("project"));
        assert_eq!(get_str(&fields, "status").as_deref(), Some("superseded"));
        assert_eq!(get_str(&fields, "superseded_by").as_deref(), Some("Newer"));
        assert_eq!(get_str(&fields, "custom").as_deref(), Some("keep"));
        assert!(crate::lens::Index::load(&vault).entries.is_empty());
    }

    #[test]
    fn same_title_never_overwrites_another_project() {
        for shared in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            if shared {
                create_shared(dir.path());
            } else {
                create_starter(dir.path());
            }
            let vault = Vault::detect(dir.path().to_owned(), Some("Claude".into())).unwrap();
            let save = |title, body, project, tags: &[String]| {
                vault.save_memory(
                    title,
                    body,
                    Kind::Core,
                    Importance::Medium,
                    tags,
                    &[],
                    project,
                )
            };
            let first = save("Current", "Atlas payload", Some("Atlas"), &[]).unwrap();
            let file = dir.path().join(&first.path);
            let original = fs::read(&file).unwrap();
            assert!(save("Current", "Wrong", Some("Boreal"), &[]).is_err());
            assert!(save(&first.title, "Wrong", None, &["project/boreal".into()]).is_err());
            assert_eq!(fs::read(file).unwrap(), original);
            let same = save("Current", "Updated", Some("atlas"), &[]).unwrap();
            assert_eq!(same.path, first.path);
            let tagged = save(
                "Tagged",
                "History",
                None,
                &["project/atlas".into(), "superseded".into()],
            )
            .unwrap();
            assert!(save("Tagged", "Wrong", Some("Boreal"), &[]).is_err());
            let again = save("Tagged", "Revised", None, &[]).unwrap();
            assert_eq!(again.path, tagged.path);
            assert_eq!(again.metadata.tags, tagged.metadata.tags);
        }
    }

    #[test]
    fn shared_vault_preserves_prefix_and_updates() {
        let dir = tempfile::tempdir().unwrap();
        create_shared(dir.path());
        let vault = Vault::detect(dir.path().to_path_buf(), Some("Codex".into())).unwrap();

        let saved = vault
            .save_memory(
                "Release Notes",
                "Use short bullet lists.",
                Kind::Core,
                Importance::Medium,
                &["preference".into()],
                &[],
                Some("Atlas"),
            )
            .unwrap();
        assert!(saved.path.starts_with("Memories/"));
        assert!(saved.title.contains(" - Codex - Release Notes"));
        assert_eq!(saved.display_title, "Release Notes");
        assert_eq!(saved.project.as_deref(), Some("Atlas"));

        let snap = vault.snapshot();
        assert_eq!(snap.counts.core, 1);
        assert_eq!(snap.counts.total, 1);
        assert_eq!(snap.overviews, vec!["Memory Index.md"]);
    }
}
