use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::notes::{is_device_name, MemoryError, Result};
use crate::vault::atomic_write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TeamAction {
    Pause,
    Resume,
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamRequest {
    pub project: String,
    pub objective: String,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default = "default_max_calls")]
    pub max_calls: u32,
    #[serde(default = "default_max_repairs")]
    pub max_repairs: u32,
    #[serde(default)]
    pub budget_cents: Option<u32>,
    #[serde(default)]
    pub reserve_cents: Option<u32>,
}

fn default_max_calls() -> u32 {
    12
}
fn default_max_repairs() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamTask {
    pub phase: String,
    pub agent: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub instruction: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub conversation: String,
    #[serde(default)]
    pub revision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamJob {
    pub id: String,
    pub spec: TeamRequest,
    #[serde(default)]
    pub workspace: String,
    #[serde(default)]
    pub created: f64,
    #[serde(default)]
    pub updated: f64,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub calls: u32,
    #[serde(default)]
    pub repairs: u32,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub tasks: Vec<TeamTask>,
    #[serde(default)]
    pub checks: Vec<String>,
    #[serde(default)]
    pub revision: String,
    #[serde(default)]
    pub batch: u32,
    #[serde(default)]
    pub contract: String,
}

impl TeamJob {
    pub fn public_json(&self) -> Value {
        let tasks: Vec<Value> = self
            .tasks
            .iter()
            .map(|t| {
                json!({
                    "phase": t.phase,
                    "agent": t.agent,
                    "files": t.files,
                    "status": t.status,
                    "attempts": t.attempts,
                    "summary": t.summary,
                    "approved": t.approved,
                    "conversation": t.conversation,
                    "revision": t.revision,
                })
            })
            .collect();
        json!({
            "id": self.id,
            "spec": self.spec,
            "created": self.created,
            "updated": self.updated,
            "state": self.state,
            "calls": self.calls,
            "repairs": self.repairs,
            "reserved_cents": self.calls * self.spec.reserve_cents.unwrap_or(0),
            "message": self.message,
            "tasks": tasks,
            "checks": self.checks,
            "revision": self.revision,
            "batch": self.batch,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentReply {
    pub conversation_id: String,
    pub status: String,
    pub response: String,
    pub file: Option<String>,
    pub action: Option<String>,
}

fn project_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$").unwrap())
}

fn key_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[0-9a-f]{12}$").unwrap())
}

fn default_teams_dir() -> Result<PathBuf> {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .map_err(|_| MemoryError::Format("Local app directory unavailable.".into()))?;
    Ok(base.join("Aion").join("teams"))
}

fn workspace_root() -> PathBuf {
    if let Ok(ws) = std::env::var("AION_WORKSPACE") {
        let trimmed = ws.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Aion-Work")
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn list_jobs() -> Vec<TeamJob> {
    let Ok(dir) = default_teams_dir() else {
        return Vec::new();
    };
    list_jobs_in_dir(&dir)
}

pub(crate) fn list_jobs_in_dir(dir: &Path) -> Vec<TeamJob> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut jobs = Vec::new();
    for entry in entries.flatten() {
        let job_file = entry.path().join("job.json");
        if let Ok(raw) = fs::read_to_string(&job_file) {
            if let Ok(job) = serde_json::from_str::<TeamJob>(&raw) {
                jobs.push(job);
            }
        }
    }
    jobs.sort_by(|a, b| b.updated.partial_cmp(&a.updated).unwrap_or(std::cmp::Ordering::Equal));
    jobs.truncate(50);
    jobs
}

pub fn validate_request(req: &TeamRequest) -> Result<()> {
    let proj = req.project.trim();
    if !project_re().is_match(proj) || is_device_name(proj) {
        return Err(MemoryError::Format(
            "Use a project name of 1-48 letters, digits, hyphens, or underscores.".into(),
        ));
    }
    let obj_len = req.objective.trim().chars().count();
    if !(5..=4000).contains(&obj_len) {
        return Err(MemoryError::Format(
            "Objective must be between 5 and 4000 characters.".into(),
        ));
    }
    if !(5..=40).contains(&req.max_calls) {
        return Err(MemoryError::Format("max_calls must be 5..=40.".into()));
    }
    if req.max_repairs > 5 {
        return Err(MemoryError::Format("max_repairs must be 0..=5.".into()));
    }
    if req.budget_cents.is_some() != req.reserve_cents.is_some() {
        return Err(MemoryError::Format(
            "Supply budget_cents and reserve_cents together.".into(),
        ));
    }
    if req.inputs.len() > 12 {
        return Err(MemoryError::Format("At most 12 input files allowed.".into()));
    }
    Ok(())
}

pub fn start_job(req: TeamRequest, _vault_root: &Path) -> Result<TeamJob> {
    let dir = default_teams_dir()?;
    start_job_in_dir(&dir, req, &workspace_root())
}

pub(crate) fn start_job_in_dir(dir: &Path, req: TeamRequest, workspace: &Path) -> Result<TeamJob> {
    validate_request(&req)?;
    fs::create_dir_all(dir)?;
    let id_full = uuid::Uuid::new_v4().simple().to_string();
    let key = id_full[..12].to_string();
    let job_dir = dir.join(&key);
    fs::create_dir_all(&job_dir)?;
    let ts = now_secs();
    let job = TeamJob {
        id: key,
        spec: req,
        workspace: workspace.to_string_lossy().to_string(),
        created: ts,
        updated: ts,
        state: "queued".into(),
        calls: 0,
        repairs: 0,
        message: "Queued for background worker.".into(),
        tasks: Vec::new(),
        checks: Vec::new(),
        revision: String::new(),
        batch: 0,
        contract: String::new(),
    };
    let json_text = serde_json::to_string(&job)
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    atomic_write(&job_dir.join("job.json"), &json_text)?;
    Ok(job)
}

pub fn control_job(key: &str, action: TeamAction) -> Result<TeamJob> {
    let dir = default_teams_dir()?;
    control_job_in_dir(&dir, key, action)
}

pub(crate) fn control_job_in_dir(dir: &Path, key: &str, action: TeamAction) -> Result<TeamJob> {
    if !key_re().is_match(key) {
        return Err(MemoryError::Format("Invalid project ID.".into()));
    }
    let job_dir = dir.join(key);
    let job_file = job_dir.join("job.json");
    let raw = fs::read_to_string(&job_file)
        .map_err(|_| MemoryError::Format("Project job not found.".into()))?;
    let mut job: TeamJob =
        serde_json::from_str(&raw).map_err(|_| MemoryError::Format("Invalid job record.".into()))?;

    let cmd = match action {
        TeamAction::Pause => {
            job.state = "paused".into();
            job.message = "Paused by user.".into();
            "pause"
        }
        TeamAction::Resume => {
            job.state = "queued".into();
            job.message = "Resumed — waiting for worker.".into();
            let _ = fs::remove_file(job_dir.join("command"));
            ""
        }
        TeamAction::Stop => {
            job.state = "stopped".into();
            job.message = "Stopped by user.".into();
            "stop"
        }
    };
    if !cmd.is_empty() {
        atomic_write(&job_dir.join("command"), cmd)?;
    }
    job.updated = now_secs();
    let json_text = serde_json::to_string(&job)
        .map_err(|e| MemoryError::Format(e.to_string()))?;
    atomic_write(&job_file, &json_text)?;
    Ok(job)
}

fn cli_executable(agent: &str) -> Result<PathBuf> {
    let local = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join("AppData/Local")))
        .map_err(|_| MemoryError::Format("LOCALAPPDATA is unavailable.".into()))?;
    if agent == "Antigravity" {
        let p = local.join("agy").join("bin").join("agy.exe");
        if p.is_file() {
            return Ok(p);
        }
        return Err(MemoryError::Format(
            "Antigravity CLI not found at %LOCALAPPDATA%\\agy\\bin\\agy.exe.".into(),
        ));
    }
    if let Ok(custom) = std::env::var("AION_CODEX_EXE") {
        let p = PathBuf::from(custom.trim());
        if p.is_absolute() && p.is_file() {
            return Ok(p);
        }
    }
    let bin_root = local.join("OpenAI").join("Codex").join("bin");
    let mut best: Option<(SystemTime, PathBuf)> = None;
    if let Ok(entries) = fs::read_dir(bin_root) {
        for entry in entries.flatten() {
            let candidate = entry.path().join("codex.exe");
            if candidate.is_file() {
                let mtime = fs::metadata(&candidate)
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                if best.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
                    best = Some((mtime, candidate));
                }
            }
        }
    }
    best.map(|(_, p)| p).ok_or_else(|| {
        MemoryError::Format("Codex CLI not found. Set AION_CODEX_EXE or sign in to Codex.".into())
    })
}

/// Explicitly delegate one text prompt (or guarded single-file task) to Codex or Antigravity CLI.
pub fn delegate_cli(agent: &str, task: &str, file: Option<&str>) -> Result<AgentReply> {
    let task = task.trim();
    if task.is_empty() || task.chars().count() > 8000 || task.contains('\0') {
        return Err(MemoryError::Format(
            "Provide a task of 1 to 8000 characters without NUL bytes.".into(),
        ));
    }
    let exe = cli_executable(agent)?;
    let ws = workspace_root();
    let mut target_path: Option<PathBuf> = None;
    let mut prompt = String::from(
        "Aion delegated task. Answer only from the supplied text. Do not use tools, access files, delegate, or save memories.\n",
    );
    if let Some(rel) = file {
        if rel.contains("..") || rel.contains('\\') || rel.starts_with('/') || rel.contains(':') {
            return Err(MemoryError::Format(
                "Use a safe relative workspace file path with forward slashes.".into(),
            ));
        }
        let full = ws.join(rel);
        let before = if full.exists() {
            let meta = fs::symlink_metadata(&full)?;
            if meta.file_type().is_symlink() || meta.len() > 48 * 1024 {
                return Err(MemoryError::Format(
                    "Target file must be a plain UTF-8 file up to 48 KiB.".into(),
                ));
            }
            Some(fs::read_to_string(&full)?)
        } else {
            None
        };
        prompt.push_str(
            "Return JSON with summary and content (complete replacement text including final newline, no fences).\n",
        );
        prompt.push_str(
            &json!({ "task": task, "filename": rel, "original": before }).to_string(),
        );
        target_path = Some(full);
    } else {
        prompt.push_str(task);
    }

    let mut cmd = Command::new(&exe);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let payload = if agent == "Antigravity" {
        cmd.args([
            "--no-server",
            "--disable-slash-commands",
            "--print-timeout",
            "90s",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ]);
        format!(
            "{}\n",
            json!({"event": "user", "message": {"content": prompt}})
        )
    } else {
        cmd.args([
            "exec",
            "--ignore-user-config",
            "--ephemeral",
            "--skip-git-repo-check",
            "--no-subagents",
            "--sandbox",
            "read-only",
            "--json",
            "-",
        ]);
        prompt
    };

    let mut child = cmd
        .spawn()
        .map_err(|e| MemoryError::Format(format!("Could not launch {agent}: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|e| MemoryError::Format(format!("{agent} execution error: {e}")))?;
    if !output.status.success() {
        return Err(MemoryError::Format(format!(
            "{agent} exited with status {}. Check CLI login and quota.",
            output.status
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut conv_id = String::new();
    let mut reply_text = String::new();
    for line in stdout.lines() {
        let Ok(evt) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if agent == "Antigravity" {
            if evt.get("event").and_then(|v| v.as_str()) == Some("result") {
                if let Some(res) = evt.get("result") {
                    conv_id = res
                        .get("conversation_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    reply_text = res
                        .get("response")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                }
            }
        } else {
            match evt.get("type").and_then(|v| v.as_str()) {
                Some("thread.started") => {
                    conv_id = evt
                        .get("thread_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                }
                Some("item.completed") => {
                    if let Some(item) = evt.get("item") {
                        if item.get("type").and_then(|v| v.as_str()) == Some("agent_message") {
                            reply_text = item
                                .get("text")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if reply_text.trim().is_empty() {
        return Err(MemoryError::Format(format!(
            "{agent} did not return a complete JSON reply."
        )));
    }

    if let (Some(full), Some(rel)) = (target_path, file) {
        let parsed: Value = serde_json::from_str(reply_text.trim())
            .map_err(|_| MemoryError::Format("Invalid edit response. No edit applied.".into()))?;
        let summary = parsed
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let content = parsed
            .get("content")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if content.trim().is_empty() || content.len() > 48 * 1024 {
            return Err(MemoryError::Format("Blank or oversized replacement rejected.".into()));
        }
        let action = if full.exists() {
            if fs::read_to_string(&full).ok().as_deref() == Some(content) {
                "unchanged"
            } else {
                "updated"
            }
        } else {
            "created"
        };
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write(&full, content)?;
        return Ok(AgentReply {
            conversation_id: conv_id,
            status: "SUCCESS".into(),
            response: summary,
            file: Some(rel.to_string()),
            action: Some(action.into()),
        });
    }

    Ok(AgentReply {
        conversation_id: conv_id,
        status: "SUCCESS".into(),
        response: reply_text,
        file: None,
        action: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_list_pause_resume_stop_team_job() {
        let dir = tempfile::tempdir().unwrap();
        let ws = tempfile::tempdir().unwrap();
        let req = TeamRequest {
            project: "ExampleApp".into(),
            objective: "Build a clean expense splitter module with tests.".into(),
            inputs: vec![],
            max_calls: 12,
            max_repairs: 1,
            budget_cents: None,
            reserve_cents: None,
        };
        let job = start_job_in_dir(dir.path(), req, ws.path()).unwrap();
        assert_eq!(job.state, "queued");
        assert_eq!(list_jobs_in_dir(dir.path()).len(), 1);

        let paused = control_job_in_dir(dir.path(), &job.id, TeamAction::Pause).unwrap();
        assert_eq!(paused.state, "paused");

        let resumed = control_job_in_dir(dir.path(), &job.id, TeamAction::Resume).unwrap();
        assert_eq!(resumed.state, "queued");

        let stopped = control_job_in_dir(dir.path(), &job.id, TeamAction::Stop).unwrap();
        assert_eq!(stopped.state, "stopped");
    }
}
