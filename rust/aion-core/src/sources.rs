use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::imports::{extract_chatgpt_branch, extract_docx_text, message_role, visible_message_text};
use crate::notes::{MemoryError, Result};
use crate::vault::{validate_plain_entry, Vault};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS batches(
    id TEXT PRIMARY KEY, label TEXT, kind TEXT, path TEXT, updated TEXT);
CREATE TABLE IF NOT EXISTS files(
    batch TEXT REFERENCES batches(id) ON DELETE CASCADE, name TEXT, fingerprint TEXT,
    PRIMARY KEY(batch,name));
CREATE TABLE IF NOT EXISTS threads(
    id TEXT PRIMARY KEY, batch TEXT REFERENCES batches(id) ON DELETE CASCADE, title TEXT,
    source TEXT, created TEXT, updated TEXT, count INTEGER, excluded INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS batch_threads ON threads(batch);
CREATE TABLE IF NOT EXISTS turns(
    thread TEXT REFERENCES threads(id) ON DELETE CASCADE, pos INTEGER, turn TEXT,
    role TEXT, author TEXT, sent TEXT, text TEXT, parent TEXT, PRIMARY KEY(thread,pos));
CREATE INDEX IF NOT EXISTS thread_turn ON turns(thread,turn);
"#;

#[derive(Debug, Clone)]
pub struct SourceBatch {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub path: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct SourceThreadSummary {
    pub id: String,
    pub title: String,
    pub source: String,
    pub created: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct SourceIndex {
    pub batches: Vec<SourceBatch>,
    pub threads: Vec<SourceThreadSummary>,
    pub excluded: Vec<SourceThreadSummary>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SourceTurn {
    pub pos: i64,
    pub turn: String,
    pub role: String,
    pub author: String,
    pub sent: String,
    pub text: String,
    pub parent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SourceThreadDetail {
    pub id: String,
    pub title: String,
    pub source: String,
    pub created: String,
    pub excluded: bool,
    pub turns: Vec<SourceTurn>,
}

#[derive(Debug, Clone)]
pub struct SourceHit {
    pub id: String,
    pub title: String,
    pub source: String,
    pub created: String,
    pub turn: String,
    pub role: String,
    pub sent: String,
    pub snippet: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct EvidenceCandidate {
    pub thread_id: String,
    pub title: String,
    pub source: String,
    pub role: String,
    pub line: usize,
    pub text: String,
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

fn key_hash(parts: &[&str]) -> String {
    let json = serde_json::to_string(parts).unwrap_or_else(|_| "[]".into());
    let digest = Sha256::digest(json.as_bytes());
    let mut out = String::with_capacity(32);
    for b in &digest[..16] {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn default_sources_dir() -> Result<PathBuf> {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .map_err(|_| MemoryError::Format("Select local app storage.".into()))?;
    Ok(base.join("Aion").join("sources"))
}

fn db_path_in_dir(dir: &Path, vault: &Vault) -> Result<PathBuf> {
    if !dir.exists() {
        fs::create_dir_all(dir)?;
    }
    validate_plain_entry(dir, true)?;
    let root_str = vault.root().to_string_lossy();
    let filename = format!("{}.sqlite3", key_hash(&[&normcase(&root_str)]));
    Ok(dir.join(filename))
}

fn open_db(dir: &Path, vault: &Vault) -> Result<Connection> {
    let path = db_path_in_dir(dir, vault)?;
    let conn = Connection::open(&path)
        .map_err(|e| MemoryError::Format(format!("Sources database error: {e}")))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| MemoryError::Format(format!("Sources database error: {e}")))?;
    conn.execute_batch(SCHEMA)
        .map_err(|e| MemoryError::Format(format!("Sources schema error: {e}")))?;
    Ok(conn)
}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn summaries(vault: &Vault) -> Vec<SourceThreadSummary> {
    let Ok(dir) = default_sources_dir() else {
        return Vec::new();
    };
    summaries_in_dir(&dir, vault)
}

pub(crate) fn summaries_in_dir(dir: &Path, vault: &Vault) -> Vec<SourceThreadSummary> {
    let Ok(root_str) = std::env::var("AION_NO_SOURCES").map(|_| String::new()) else {
        return load_summaries(dir, vault);
    };
    let _ = root_str;
    Vec::new()
}

fn load_summaries(dir: &Path, vault: &Vault) -> Vec<SourceThreadSummary> {
    let root_str = vault.root().to_string_lossy();
    let db_file = dir.join(format!("{}.sqlite3", key_hash(&[&normcase(&root_str)])));
    if !db_file.exists() {
        return Vec::new();
    }
    let Ok(conn) = open_db(dir, vault) else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT id, title, source, created, count FROM threads WHERE excluded=0 ORDER BY updated DESC LIMIT 120",
    ) else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], |row| {
        Ok(SourceThreadSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            source: row.get(2)?,
            created: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            count: row.get::<_, i64>(4)?.max(0) as usize,
        })
    }) else {
        return Vec::new();
    };
    rows.filter_map(|r| r.ok()).collect()
}

pub fn index(vault: &Vault) -> Result<SourceIndex> {
    let dir = default_sources_dir()?;
    index_in_dir(&dir, vault)
}

pub(crate) fn index_in_dir(dir: &Path, vault: &Vault) -> Result<SourceIndex> {
    let conn = open_db(dir, vault)?;
    let mut batches = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT b.id, b.label, b.kind, b.path, COUNT(t.id) FROM batches b LEFT JOIN threads t ON t.batch=b.id AND t.excluded=0 GROUP BY b.id ORDER BY b.updated DESC",
            )
            .map_err(|e| MemoryError::Format(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(SourceBatch {
                    id: row.get(0)?,
                    label: row.get(1)?,
                    kind: row.get(2)?,
                    path: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    count: row.get::<_, i64>(4)?.max(0) as usize,
                })
            })
            .map_err(|e| MemoryError::Format(e.to_string()))?;
        for r in rows.flatten() {
            batches.push(r);
        }
    }

    let mut threads = Vec::new();
    let mut excluded = Vec::new();
    let mut sources_set = std::collections::BTreeSet::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT id, title, source, created, count, excluded FROM threads ORDER BY updated DESC LIMIT 300",
            )
            .map_err(|e| MemoryError::Format(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    SourceThreadSummary {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        source: row.get(2)?,
                        created: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                        count: row.get::<_, i64>(4)?.max(0) as usize,
                    },
                    row.get::<_, i64>(5)? != 0,
                ))
            })
            .map_err(|e| MemoryError::Format(e.to_string()))?;
        for (item, is_ex) in rows.flatten() {
            if is_ex {
                excluded.push(item);
            } else {
                sources_set.insert(item.source.clone());
                threads.push(item);
            }
        }
    }

    Ok(SourceIndex {
        batches,
        threads,
        excluded,
        sources: sources_set.into_iter().collect(),
    })
}

pub fn search(
    vault: &Vault,
    query: &str,
    source_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<SourceHit>> {
    let dir = default_sources_dir()?;
    search_in_dir(&dir, vault, query, source_filter, limit)
}

pub(crate) fn search_in_dir(
    dir: &Path,
    vault: &Vault,
    query: &str,
    source_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<SourceHit>> {
    let root_str = vault.root().to_string_lossy();
    let db_file = dir.join(format!("{}.sqlite3", key_hash(&[&normcase(&root_str)])));
    if !db_file.exists() {
        return Ok(Vec::new());
    }
    let conn = open_db(dir, vault)?;
    let q = query.trim().to_lowercase();
    let sf = source_filter
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let like = format!("%{q}%");
    let sql = if q.is_empty() {
        "SELECT th.id, th.title, th.source, th.created, tu.turn, tu.role, tu.sent, tu.text, tu.pos
         FROM threads th JOIN turns tu ON tu.thread=th.id
         WHERE th.excluded=0
         ORDER BY th.updated DESC, tu.pos ASC LIMIT ?1"
    } else {
        "SELECT th.id, th.title, th.source, th.created, tu.turn, tu.role, tu.sent, tu.text, tu.pos
         FROM threads th JOIN turns tu ON tu.thread=th.id
         WHERE th.excluded=0 AND (LOWER(tu.text) LIKE ?2 OR LOWER(th.title) LIKE ?2)
         ORDER BY th.updated DESC, tu.pos ASC LIMIT ?1"
    };
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    let cap = limit.clamp(1, 100) as i64;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<SourceHit> {
        let text: String = row.get(7)?;
        let pos: i64 = row.get(8)?;
        let snippet = snippet_for(&text, &q);
        Ok(SourceHit {
            id: row.get(0)?,
            title: row.get(1)?,
            source: row.get(2)?,
            created: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
            turn: row.get(4)?,
            role: row.get(5)?,
            sent: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
            snippet,
            line: (pos.max(0) as usize) + 1,
        })
    };
    let iter = if q.is_empty() {
        stmt.query_map(params![cap], map_row)
    } else {
        stmt.query_map(params![cap, like], map_row)
    }
    .map_err(|e| MemoryError::Format(e.to_string()))?;

    let mut out = Vec::new();
    for hit in iter.flatten() {
        if let Some(ref filter) = sf {
            if hit.source.to_lowercase() != *filter {
                continue;
            }
        }
        out.push(hit);
    }
    Ok(out)
}

fn snippet_for(text: &str, q: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = flat.chars().collect();
    let start = if !q.is_empty() {
        flat.to_lowercase()
            .find(q)
            .map(|bi| flat[..bi.min(flat.len())].chars().count().saturating_sub(55))
            .unwrap_or(0)
    } else {
        0
    };
    let end = (start + 200).min(chars.len());
    let mut s = String::new();
    if start > 0 {
        s.push('…');
    }
    let body: String = chars[start..end].iter().collect();
    s.push_str(body.trim());
    if end < chars.len() {
        s.push('…');
    }
    s
}

pub fn read_thread(vault: &Vault, thread_id: &str) -> Result<SourceThreadDetail> {
    let dir = default_sources_dir()?;
    read_thread_in_dir(&dir, vault, thread_id)
}

pub(crate) fn read_thread_in_dir(
    dir: &Path,
    vault: &Vault,
    thread_id: &str,
) -> Result<SourceThreadDetail> {
    let conn = open_db(dir, vault)?;
    let (id, title, source, created, excluded): (String, String, String, String, bool) = conn
        .query_row(
            "SELECT id, title, source, created, excluded FROM threads WHERE id=?1",
            params![thread_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    row.get::<_, i64>(4)? != 0,
                ))
            },
        )
        .map_err(|_| MemoryError::Format("Source thread not found.".into()))?;

    let mut stmt = conn
        .prepare(
            "SELECT pos, turn, role, author, sent, text, parent FROM turns WHERE thread=?1 ORDER BY pos ASC",
        )
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    let rows = stmt
        .query_map(params![thread_id], |row| {
            Ok(SourceTurn {
                pos: row.get(0)?,
                turn: row.get(1)?,
                role: row.get(2)?,
                author: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                sent: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                text: row.get(5)?,
                parent: row.get(6)?,
            })
        })
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    let turns = rows.filter_map(|r| r.ok()).collect();
    Ok(SourceThreadDetail {
        id,
        title,
        source,
        created,
        excluded,
        turns,
    })
}

pub fn set_excluded(vault: &Vault, thread_id: &str, excluded: bool) -> Result<()> {
    let dir = default_sources_dir()?;
    set_excluded_in_dir(&dir, vault, thread_id, excluded)
}

pub(crate) fn set_excluded_in_dir(
    dir: &Path,
    vault: &Vault,
    thread_id: &str,
    excluded: bool,
) -> Result<()> {
    let conn = open_db(dir, vault)?;
    conn.execute(
        "UPDATE threads SET excluded=?1 WHERE id=?2",
        params![if excluded { 1 } else { 0 }, thread_id],
    )
    .map_err(|e| MemoryError::Format(e.to_string()))?;
    Ok(())
}

pub fn delete_batch(vault: &Vault, batch_id: &str) -> Result<()> {
    let dir = default_sources_dir()?;
    delete_batch_in_dir(&dir, vault, batch_id)
}

pub(crate) fn delete_batch_in_dir(dir: &Path, vault: &Vault, batch_id: &str) -> Result<()> {
    let conn = open_db(dir, vault)?;
    conn.execute("DELETE FROM batches WHERE id=?1", params![batch_id])
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    Ok(())
}

fn upsert_batch(conn: &Connection, kind: &str, label: &str, ref_str: &str, path: &str) -> Result<String> {
    let id = key_hash(&[kind, ref_str]);
    let now = now_iso();
    conn.execute(
        "INSERT INTO batches(id, label, kind, path, updated) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET label=excluded.label, updated=excluded.updated",
        params![id, label, kind, path, now],
    )
    .map_err(|e| MemoryError::Format(e.to_string()))?;
    Ok(id)
}

fn save_thread(
    conn: &Connection,
    batch_id: &str,
    origin: &str,
    thread_ref: &str,
    title: &str,
    source: &str,
    created: &str,
    turns: &[(String, String, String, String)], // (role, author, sent, text)
) -> Result<bool> {
    if turns.is_empty() {
        return Ok(false);
    }
    let tid = key_hash(&[batch_id, origin, thread_ref]);
    let ex: Option<i64> = conn
        .query_row("SELECT excluded FROM threads WHERE id=?1", params![tid], |r| r.get(0))
        .ok();
    if ex == Some(1) {
        return Ok(false);
    }
    let now = now_iso();
    let created_val = if created.is_empty() { &now } else { created };
    let title_clipped: String = title.chars().take(250).collect();
    conn.execute(
        "INSERT OR REPLACE INTO threads(id, batch, title, source, created, updated, count, excluded)
         VALUES(?1,?2,?3,?4,?5,?6,?7,0)",
        params![tid, batch_id, title_clipped, source, created_val, now, turns.len() as i64],
    )
    .map_err(|e| MemoryError::Format(e.to_string()))?;
    conn.execute("DELETE FROM turns WHERE thread=?1", params![tid])
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    for (pos, (role, author, sent, text)) in turns.iter().enumerate() {
        let turn_id = key_hash(&[&tid, &pos.to_string()]);
        let clean = text.replace('\0', " ");
        let parent = if pos > 0 {
            Some(key_hash(&[&tid, &(pos - 1).to_string()]))
        } else {
            None
        };
        conn.execute(
            "INSERT INTO turns(thread, pos, turn, role, author, sent, text, parent)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![tid, pos as i64, turn_id, role, author, sent, clean, parent],
        )
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    }
    Ok(true)
}

pub fn import_file(vault: &Vault, file_path: &Path) -> Result<usize> {
    let dir = default_sources_dir()?;
    import_file_in_dir(&dir, vault, file_path)
}

pub(crate) fn import_file_in_dir(dir: &Path, vault: &Vault, file_path: &Path) -> Result<usize> {
    let meta = fs::symlink_metadata(file_path)?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(MemoryError::Format("Select a plain file.".into()));
    }
    if meta.len() > 23 * 1024 * 1024 {
        return Err(MemoryError::Format("Select a file up to 23 MiB.".into()));
    }
    let name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("import");
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let bytes = fs::read(file_path)?;
    let conn = open_db(dir, vault)?;
    let batch_id = upsert_batch(
        &conn,
        "file",
        name,
        &file_path.to_string_lossy(),
        &file_path.to_string_lossy(),
    )?;
    let mut imported = 0usize;

    match ext.as_str() {
        "txt" | "md" | "csv" => {
            let text = String::from_utf8_lossy(&bytes).to_string();
            let src = match ext.as_str() {
                "md" => "Markdown",
                "csv" => "CSV",
                _ => "Text",
            };
            let turns = vec![("document".into(), String::new(), now_iso(), text)];
            if save_thread(&conn, &batch_id, name, name, name, src, "", &turns)? {
                imported += 1;
            }
        }
        "docx" => {
            let text = extract_docx_text(&bytes)?;
            let turns = vec![("document".into(), String::new(), now_iso(), text)];
            if save_thread(&conn, &batch_id, name, name, name, "DOCX", "", &turns)? {
                imported += 1;
            }
        }
        "json" => {
            let val: Value = serde_json::from_slice(&bytes)
                .map_err(|_| MemoryError::Format("Invalid JSON export file.".into()))?;
            let chats: Vec<&Value> = match &val {
                Value::Array(arr) => arr.iter().collect(),
                obj => vec![obj],
            };
            for (idx, chat) in chats.iter().enumerate() {
                let (source, title, messages): (&str, String, Vec<Value>) =
                    if chat.get("mapping").is_some() {
                        (
                            "ChatGPT",
                            chat.get("title")
                                .and_then(|t| t.as_str())
                                .unwrap_or("ChatGPT conversation")
                                .to_string(),
                            extract_chatgpt_branch(chat),
                        )
                    } else if let Some(arr) = chat.get("chat_messages").and_then(|v| v.as_array()) {
                        (
                            "Claude",
                            chat.get("name")
                                .and_then(|t| t.as_str())
                                .unwrap_or("Claude conversation")
                                .to_string(),
                            arr.clone(),
                        )
                    } else if let Some(arr) = chat
                        .get("messages")
                        .or_else(|| chat.get("contents"))
                        .and_then(|v| v.as_array())
                    {
                        (
                            "JSON",
                            chat.get("title")
                                .and_then(|t| t.as_str())
                                .unwrap_or(name)
                                .to_string(),
                            arr.clone(),
                        )
                    } else {
                        ("JSON", name.to_string(), vec![(*chat).clone()])
                    };
                let mut turns = Vec::new();
                for msg in messages {
                    let text = visible_message_text(&msg);
                    if text.is_empty() {
                        continue;
                    }
                    let role = message_role(&msg);
                    let sent = msg
                        .get("create_time")
                        .or_else(|| msg.get("created_at"))
                        .map(|v| v.to_string().trim_matches('"').to_string())
                        .unwrap_or_default();
                    turns.push((role, String::new(), sent, text));
                }
                let tref = chat
                    .get("id")
                    .or_else(|| chat.get("uuid"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("{name}-{idx}"));
                if save_thread(&conn, &batch_id, name, &tref, &title, source, "", &turns)? {
                    imported += 1;
                }
            }
        }
        _ => {
            return Err(MemoryError::Format(
                "Supported archive formats: .txt, .md, .json, .csv, .docx.".into(),
            ))
        }
    }
    Ok(imported)
}

pub fn import_folder(vault: &Vault, folder: &Path) -> Result<usize> {
    let dir = default_sources_dir()?;
    import_folder_in_dir(&dir, vault, folder)
}

pub(crate) fn import_folder_in_dir(dir: &Path, vault: &Vault, folder: &Path) -> Result<usize> {
    validate_plain_entry(folder, true)?;
    let label = folder
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Folder");
    let conn = open_db(dir, vault)?;
    let batch_id = upsert_batch(
        &conn,
        "folder",
        label,
        &folder.to_string_lossy(),
        &folder.to_string_lossy(),
    )?;
    let mut stack = vec![folder.to_path_buf()];
    let mut count = 0usize;
    while let Some(cur) = stack.pop() {
        if count >= 200 {
            break;
        }
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(p);
            } else if meta.is_file() && meta.len() <= 2 * 1024 * 1024 {
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(ext.as_str(), "md" | "txt" | "csv") {
                    if let Ok(text) = fs::read_to_string(&p) {
                        let rel = p.strip_prefix(folder).unwrap_or(&p).to_string_lossy().to_string();
                        let src = if ext == "md" { "Markdown" } else if ext == "csv" { "CSV" } else { "Text" };
                        let turns = vec![("document".into(), String::new(), now_iso(), text)];
                        if save_thread(&conn, &batch_id, &rel, &rel, &rel, src, "", &turns)? {
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    Ok(count)
}

pub fn import_git_repo(vault: &Vault, repo: &Path) -> Result<usize> {
    let dir = default_sources_dir()?;
    import_git_repo_in_dir(&dir, vault, repo)
}

pub(crate) fn import_git_repo_in_dir(dir: &Path, vault: &Vault, repo: &Path) -> Result<usize> {
    validate_plain_entry(repo, true)?;
    let out = Command::new("git")
        .args([
            "-C",
            &repo.to_string_lossy(),
            "log",
            "-n",
            "100",
            "--date=iso-strict",
            "--format=%H%x1f%an%x1f%aI%x1f%s%x1f%b%x1e",
        ])
        .output()
        .map_err(|e| MemoryError::Format(format!("Could not run git: {e}")))?;
    if !out.status.success() {
        return Err(MemoryError::Format("Not a readable Git repository.".into()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut turns = Vec::new();
    for rec in text.split('\x1e') {
        let fields: Vec<&str> = rec.trim().split('\x1f').collect();
        if fields.len() < 4 || fields[0].is_empty() {
            continue;
        }
        let body = fields.get(4).copied().unwrap_or("").trim();
        let full = if body.is_empty() {
            format!("{} — {}", &fields[0][..fields[0].len().min(9)], fields[3])
        } else {
            format!("{} — {}\n{}", &fields[0][..fields[0].len().min(9)], fields[3], body)
        };
        turns.push(("document".into(), fields[1].to_string(), fields[2].to_string(), full));
    }
    if turns.is_empty() {
        return Ok(0);
    }
    let label = repo.file_name().and_then(|s| s.to_str()).unwrap_or("Git repo");
    let conn = open_db(dir, vault)?;
    let batch_id = upsert_batch(
        &conn,
        "git",
        label,
        &repo.to_string_lossy(),
        &repo.to_string_lossy(),
    )?;
    if save_thread(
        &conn,
        &batch_id,
        label,
        &format!("git:{label}"),
        &format!("Git history · {label}"),
        "Git",
        "",
        &turns,
    )? {
        Ok(turns.len())
    } else {
        Ok(0)
    }
}

/// Extract short factual-looking excerpts from archived sources for Organize -> Evidence review.
pub fn extract_evidence(vault: &Vault, limit: usize) -> Vec<EvidenceCandidate> {
    let Ok(dir) = default_sources_dir() else {
        return Vec::new();
    };
    let Ok(hits) = search_in_dir(&dir, vault, "", None, 120) else {
        return Vec::new();
    };
    let cues = [
        "decided", "prefer", "always", "never", "use ", "switch", "switched", "chose", "agree",
        "must ", "requirement", "deadline", "architecture", "default",
    ];
    let mut out = Vec::new();
    for hit in hits {
        let lower = hit.snippet.to_lowercase();
        if hit.snippet.chars().count() >= 20 && cues.iter().any(|c| lower.contains(c)) {
            out.push(EvidenceCandidate {
                thread_id: hit.id,
                title: hit.title,
                source: hit.source,
                role: hit.role,
                line: hit.line,
                text: hit.snippet,
            });
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_starter(root: &Path) -> Vault {
        for f in ["01_Core_Memory", "02_Episodic_Logs", "03_Entities"] {
            fs::create_dir_all(root.join(f)).unwrap();
        }
        Vault::detect(root.to_path_buf(), None).unwrap()
    }

    #[test]
    fn imports_searches_excludes_and_deletes_sources_in_sqlite() {
        let vault_dir = tempfile::tempdir().unwrap();
        let db_dir = tempfile::tempdir().unwrap();
        let src_dir = tempfile::tempdir().unwrap();
        let vault = make_starter(vault_dir.path());

        let md = src_dir.path().join("design.md");
        fs::write(&md, "We decided to use Rust and OpenGL for Aion.").unwrap();

        let n = import_file_in_dir(db_dir.path(), &vault, &md).unwrap();
        assert_eq!(n, 1);

        let idx = index_in_dir(db_dir.path(), &vault).unwrap();
        assert_eq!(idx.batches.len(), 1);
        assert_eq!(idx.threads.len(), 1);
        let tid = idx.threads[0].id.clone();

        let hits = search_in_dir(db_dir.path(), &vault, "opengl", None, 10).unwrap();
        assert_eq!(hits.len(), 1);

        let detail = read_thread_in_dir(db_dir.path(), &vault, &tid).unwrap();
        assert_eq!(detail.turns.len(), 1);

        set_excluded_in_dir(db_dir.path(), &vault, &tid, true).unwrap();
        assert!(search_in_dir(db_dir.path(), &vault, "opengl", None, 10)
            .unwrap()
            .is_empty());

        delete_batch_in_dir(db_dir.path(), &vault, &idx.batches[0].id).unwrap();
        assert!(index_in_dir(db_dir.path(), &vault).unwrap().batches.is_empty());
    }
}
