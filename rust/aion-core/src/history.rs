use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::lens::{classify, Scope};
use crate::notes::{get_str, get_tags, split_frontmatter, MemoryError, Note, Result};
use crate::vault::{atomic_write, validate_plain_entry, Vault};

pub const MAX_VERSIONS: usize = 20;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredVersion {
    saved_at: DateTime<Utc>,
    markdown: String,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub revision: String,
    pub saved_at: DateTime<Utc>,
    pub bytes: usize,
    pub markdown: String,
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn normcase(s: &str) -> String {
    #[cfg(windows)]
    {
        s.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        s.to_string()
    }
}

fn default_history_dir() -> Result<PathBuf> {
    let base = if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local)
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".local").join("share")
    } else {
        return Err(MemoryError::Format(
            "History requires a local data directory.".into(),
        ));
    };
    Ok(base.join("Aion").join("history"))
}

fn ensure_dir(dir: &Path) -> Result<()> {
    if !dir.exists() {
        fs::create_dir_all(dir)?;
    }
    validate_plain_entry(dir, true)
        .map(|_| ())
}

fn setting_path(dir: &Path, vault: &Vault) -> PathBuf {
    let root_str = vault.root().to_string_lossy();
    let key = sha256_hex(normcase(&root_str).as_bytes());
    dir.join(format!("{key}.setting"))
}

fn archive_path(dir: &Path, vault: &Vault, note: &Note) -> PathBuf {
    let root_str = vault.root().to_string_lossy();
    let key = format!(
        "{}\0{}\0{}\0{}",
        normcase(&root_str),
        normcase(&note.path),
        note.metadata.id,
        note.metadata.kind.as_str()
    );
    dir.join(format!("{}.history", sha256_hex(key.as_bytes())))
}

pub fn is_enabled(vault: &Vault) -> bool {
    default_history_dir()
        .map(|dir| is_enabled_in_dir(&dir, vault))
        .unwrap_or(false)
}

pub(crate) fn is_enabled_in_dir(dir: &Path, vault: &Vault) -> bool {
    let path = setting_path(dir, vault);
    if !path.exists() {
        return std::env::var("AION_HISTORY").ok().as_deref() == Some("1");
    }
    if validate_plain_entry(&path, false).is_err() {
        return false;
    }
    fs::read(&path)
        .map(|b| b.starts_with(b"on\n") && b.len() <= 4)
        .unwrap_or(false)
}

pub fn set_enabled(vault: &Vault, value: bool) -> Result<()> {
    let dir = default_history_dir()?;
    set_enabled_in_dir(&dir, vault, value)
}

pub(crate) fn set_enabled_in_dir(dir: &Path, vault: &Vault, value: bool) -> Result<()> {
    let _guard = vault.write_lock()?;
    if dir.starts_with(vault.root()) {
        return Err(MemoryError::Format(
            "History must be stored outside the vault.".into(),
        ));
    }
    ensure_dir(dir)?;
    let path = setting_path(dir, vault);
    if path.exists() {
        validate_plain_entry(&path, false)?;
    }
    atomic_write(&path, if value { "on\n" } else { "off\n" })
}

fn load_archive(path: &Path) -> Result<Vec<StoredVersion>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    validate_plain_entry(path, false)?;
    let meta = fs::metadata(path)?;
    let err_msg = "Damaged note history. The current note has not been replaced.";
    if meta.len() > (6 * MAX_BYTES + 8192) as u64 {
        return Err(MemoryError::Format(err_msg.into()));
    }
    let bytes = fs::read(path)?;
    let Some(nl) = bytes.iter().position(|&b| b == b'\n') else {
        return Err(MemoryError::Format(err_msg.into()));
    };
    let checksum = &bytes[..nl];
    let raw = &bytes[nl + 1..];
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mut hasher_input = Vec::with_capacity(stem.len() + raw.len());
    hasher_input.extend_from_slice(stem.as_bytes());
    hasher_input.extend_from_slice(raw);
    let expected = sha256_hex(&hasher_input);
    if checksum != expected.as_bytes() {
        return Err(MemoryError::Format(err_msg.into()));
    }
    let versions: Vec<StoredVersion> =
        serde_json::from_slice(raw).map_err(|_| MemoryError::Format(err_msg.into()))?;
    let total_bytes: usize = versions.iter().map(|v| v.markdown.len()).sum();
    if versions.len() > MAX_VERSIONS || total_bytes > MAX_BYTES {
        return Err(MemoryError::Format(err_msg.into()));
    }
    Ok(versions)
}

fn write_archive(path: &Path, versions: &[StoredVersion]) -> Result<()> {
    let raw = serde_json::to_vec(versions)
        .map_err(|e| MemoryError::Format(format!("Failed to serialize history: {e}")))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mut hasher_input = Vec::with_capacity(stem.len() + raw.len());
    hasher_input.extend_from_slice(stem.as_bytes());
    hasher_input.extend_from_slice(&raw);
    let checksum = sha256_hex(&hasher_input);
    let mut payload = String::with_capacity(checksum.len() + 1 + raw.len());
    payload.push_str(&checksum);
    payload.push('\n');
    payload.push_str(
        std::str::from_utf8(&raw)
            .map_err(|_| MemoryError::Format("History JSON must be valid UTF-8.".into()))?,
    );
    atomic_write(path, &payload)
}

/// Snapshot `previous` before overwriting it on disk. Caller must hold vault write lock.
pub(crate) fn before_replace(vault: &Vault, previous: &Note, new_size: usize) -> Result<()> {
    if !is_enabled(vault) {
        return Ok(());
    }
    let dir = default_history_dir()?;
    before_replace_in_dir(&dir, vault, previous, new_size)
}

pub(crate) fn before_replace_in_dir(
    dir: &Path,
    vault: &Vault,
    previous: &Note,
    new_size: usize,
) -> Result<()> {
    if !is_enabled_in_dir(dir, vault) {
        return Ok(());
    }
    let mut remaining = MAX_BYTES as isize - previous.markdown.len() as isize;
    if remaining < 0 || new_size > MAX_BYTES {
        return Err(MemoryError::Format(
            "This note exceeds the 4 MiB history limit. Edit cancelled.".into(),
        ));
    }
    ensure_dir(dir)?;
    let path = archive_path(dir, vault, previous);
    let versions = load_archive(&path)?;
    if versions
        .first()
        .map(|v| v.markdown == previous.markdown)
        .unwrap_or(false)
    {
        return Ok(());
    }
    let mut keep = vec![StoredVersion {
        saved_at: Utc::now(),
        markdown: previous.markdown.clone(),
    }];
    for v in versions.into_iter().take(MAX_VERSIONS - 1) {
        remaining -= v.markdown.len() as isize;
        if remaining < 0 {
            break;
        }
        keep.push(v);
    }
    write_archive(&path, &keep)
}

pub fn list_versions(vault: &Vault, rel_path: &str) -> Result<Vec<HistoryEntry>> {
    let dir = default_history_dir()?;
    list_versions_in_dir(&dir, vault, rel_path)
}

/// Look up edit times for an existing lens selection without rereading the vault.
/// Disabled history returns None. Only one archive is decoded at a time, and no
/// historical text is passed to the graph or to context export.
pub fn revision_times<'a>(
    vault: &Vault,
    notes: impl IntoIterator<Item = &'a Note>,
) -> Option<BTreeMap<&'a str, Result<Vec<DateTime<Utc>>>>> {
    revision_times_in_dir(&default_history_dir().ok()?, vault, notes)
}

fn revision_times_in_dir<'a>(
    dir: &Path,
    vault: &Vault,
    notes: impl IntoIterator<Item = &'a Note>,
) -> Option<BTreeMap<&'a str, Result<Vec<DateTime<Utc>>>>> {
    if !is_enabled_in_dir(dir, vault) {
        return None;
    }
    let mut times = BTreeMap::new();
    for note in notes {
        let versions = load_archive(&archive_path(dir, vault, note));
        if !matches!(&versions, Ok(v) if v.is_empty()) {
            times.insert(
                note.path.as_str(),
                versions.and_then(|v| scoped_times(note, v)),
            );
        }
    }
    Some(times)
}

fn scoped_times(current: &Note, versions: Vec<StoredVersion>) -> Result<Vec<DateTime<Utc>>> {
    let Some((scope, _)) = classify(current) else {
        return Ok(Vec::new());
    };
    // Archive keys do not include the project. Recheck each older version
    // against the same rules that admitted the current note to Context Lens.
    let mut archived = current.clone();
    let mut times = Vec::new();
    for version in versions {
        let (fields, _) = split_frontmatter(&version.markdown)?;
        archived.project = get_str(&fields, "project");
        archived.metadata.tags = get_tags(&fields);
        archived.markdown = version.markdown;
        if let Some((prior, _)) = classify(&archived) {
            let same = match (&prior, &scope) {
                (Scope::Project(a), Scope::Project(b)) => a.to_lowercase() == b.to_lowercase(),
                _ => prior == scope,
            };
            if same {
                times.push(version.saved_at);
            }
        }
    }
    Ok(times)
}

pub(crate) fn list_versions_in_dir(
    dir: &Path,
    vault: &Vault,
    rel_path: &str,
) -> Result<Vec<HistoryEntry>> {
    if !is_enabled_in_dir(dir, vault) {
        return Ok(Vec::new());
    }
    let current = vault.read_memory(rel_path)?;
    let path = archive_path(dir, vault, &current);
    let versions = load_archive(&path)?;
    Ok(versions
        .into_iter()
        .map(|v| {
            let json = serde_json::to_vec(&v).unwrap_or_default();
            let revision = sha256_hex(&json);
            let bytes = v.markdown.len();
            HistoryEntry {
                revision,
                saved_at: v.saved_at,
                bytes,
                markdown: v.markdown,
            }
        })
        .collect())
}

pub fn restore_version(vault: &Vault, rel_path: &str, revision: &str) -> Result<Note> {
    let dir = default_history_dir()?;
    restore_version_in_dir(&dir, vault, rel_path, revision)
}

pub(crate) fn restore_version_in_dir(
    dir: &Path,
    vault: &Vault,
    rel_path: &str,
    revision: &str,
) -> Result<Note> {
    let _guard = vault.write_lock()?;
    if !is_enabled_in_dir(dir, vault) {
        return Err(MemoryError::Format("Note history is disabled.".into()));
    }
    let current = vault.read_memory(rel_path)?;
    let path = archive_path(dir, vault, &current);
    let versions = load_archive(&path)?;
    let selected = versions
        .into_iter()
        .find(|v| {
            let json = serde_json::to_vec(v).unwrap_or_default();
            sha256_hex(&json) == revision
        })
        .ok_or_else(|| MemoryError::Format("Unknown note revision.".into()))?;
    if current.markdown != selected.markdown {
        before_replace_in_dir(dir, vault, &current, selected.markdown.len())?;
        vault.replace_markdown_unlocked(rel_path, &selected.markdown)?;
    }
    vault.read_memory(rel_path)
}

pub fn clear_history(vault: &Vault, rel_path: &str) -> Result<()> {
    let dir = default_history_dir()?;
    clear_history_in_dir(&dir, vault, rel_path)
}

pub(crate) fn clear_history_in_dir(dir: &Path, vault: &Vault, rel_path: &str) -> Result<()> {
    let _guard = vault.write_lock()?;
    if !is_enabled_in_dir(dir, vault) {
        return Err(MemoryError::Format("Note history is disabled.".into()));
    }
    let current = vault.read_memory(rel_path)?;
    let path = archive_path(dir, vault, &current);
    if path.exists() {
        validate_plain_entry(&path, false)?;
        fs::remove_file(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::{Importance, Kind};

    fn make_starter(root: &Path) -> Vault {
        for folder in ["01_Core_Memory", "02_Episodic_Logs", "03_Entities"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        Vault::detect(root.to_path_buf(), None).unwrap()
    }

    #[test]
    fn timeline_respects_history_setting_scope_and_integrity() {
        let vault_dir = tempfile::tempdir().unwrap();
        let hist_dir = tempfile::tempdir().unwrap();
        let vault = make_starter(vault_dir.path());
        let path = "01_Core_Memory/Plan.md";
        fs::write(
            vault.root().join(path),
            "---\nproject: Atlas\n---\nCurrent plan",
        )
        .unwrap();
        let current = vault.read_memory(path).unwrap();
        let versions = [
            "project: Boreal",
            "project: Atlas\nstatus: retired",
            "project: Atlas\ntags: [project/boreal]",
            "tags: [project/atlas]",
            "project: ATLAS",
        ]
        .into_iter()
        .enumerate()
        .map(|(day, fields)| StoredVersion {
            saved_at: DateTime::from_timestamp(day as i64 * 86_400, 0).unwrap(),
            markdown: format!("---\n{fields}\n---\nPrevious plan"),
        })
        .collect::<Vec<_>>();
        let archive = archive_path(hist_dir.path(), &vault, &current);
        let timeline = || revision_times_in_dir(hist_dir.path(), &vault, [&current]);
        set_enabled_in_dir(hist_dir.path(), &vault, true).unwrap();
        assert!(timeline().unwrap().is_empty());
        write_archive(&archive, &versions).unwrap();
        let dates = timeline().unwrap().remove(path).unwrap().unwrap();
        assert_eq!(dates, [versions[3].saved_at, versions[4].saved_at]);
        set_enabled_in_dir(hist_dir.path(), &vault, false).unwrap();
        assert!(timeline().is_none());
        fs::write(archive, "broken").unwrap();
        set_enabled_in_dir(hist_dir.path(), &vault, true).unwrap();
        assert!(timeline().unwrap()[path].is_err());
    }

    #[test]
    fn snapshot_restore_tamper_check_and_clear() {
        let vault_dir = tempfile::tempdir().unwrap();
        let hist_dir = tempfile::tempdir().unwrap();
        let vault = make_starter(vault_dir.path());

        assert!(!is_enabled_in_dir(hist_dir.path(), &vault));
        set_enabled_in_dir(hist_dir.path(), &vault, true).unwrap();
        assert!(is_enabled_in_dir(hist_dir.path(), &vault));

        let saved = vault
            .save_memory(
                "Plan",
                "Version one content.",
                Kind::Core,
                Importance::Medium,
                &["plan".into()],
                &[],
                None,
            )
            .unwrap();
        let v1 = vault.read_memory(&saved.path).unwrap();

        before_replace_in_dir(hist_dir.path(), &vault, &v1, 200).unwrap();
        vault
            .update_note_body(&saved.path, "Version two content.")
            .unwrap();

        let entries = list_versions_in_dir(hist_dir.path(), &vault, &saved.path).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].markdown.contains("Version one content."));

        let restored =
            restore_version_in_dir(hist_dir.path(), &vault, &saved.path, &entries[0].revision)
                .unwrap();
        assert!(restored.content.contains("Version one content."));

        // Reversible: Version two is now in history too.
        let entries_after = list_versions_in_dir(hist_dir.path(), &vault, &saved.path).unwrap();
        assert_eq!(entries_after.len(), 2);

        // Tamper detection
        let archive = archive_path(hist_dir.path(), &vault, &restored);
        let mut raw = fs::read_to_string(&archive).unwrap();
        raw.push('X');
        fs::write(&archive, raw).unwrap();
        assert!(list_versions_in_dir(hist_dir.path(), &vault, &saved.path).is_err());

        // Clear history
        clear_history_in_dir(hist_dir.path(), &vault, &saved.path).unwrap();
        assert!(list_versions_in_dir(hist_dir.path(), &vault, &saved.path)
            .unwrap()
            .is_empty());
    }
}
