//! On-demand, local passage search over the current Lens selection.
use aion_core::{
    lens::{Filter, Index},
    AskResponse, AskSourceHit, Vault,
};
use eframe::egui;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

struct Request {
    root: PathBuf,
    filter: Filter,
    query: String,
}

#[derive(Default)]
pub(super) struct Ask {
    pub(super) query: String,
    pub(super) results: Vec<AskSourceHit>,
    pub(super) mode: Option<&'static str>,
    pub(super) error: Option<String>,
    request: Option<Request>,
    pending: Option<Receiver<Result<AskResponse, String>>>,
}

impl Ask {
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Each submission has its own channel. Dropping the old receiver also
    /// discards replies that were already queued when a selection changed.
    pub(super) fn invalidate(&mut self) {
        let query = std::mem::take(&mut self.query);
        self.clear();
        self.query = query;
    }

    pub(super) fn submit(
        &mut self,
        ctx: &egui::Context,
        vault: &Vault,
        filter: &Filter,
        index: &Index,
        visible: &[usize],
    ) {
        self.invalidate();
        if self.query.trim().is_empty() {
            return;
        }
        let paths: BTreeSet<_> = visible
            .iter()
            .filter_map(|&i| index.entries.get(i))
            .map(|entry| entry.note.path.clone())
            .collect();
        self.request = Some(Request {
            root: vault.root().to_owned(),
            filter: filter.clone(),
            query: self.query.clone(),
        });
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let filter = filter.clone();
        let vault = vault.clone();
        let query = retrieval_query(&self.query);
        let worker = thread::Builder::new()
            .name("visual-ask".into())
            .spawn(move || {
                let result = if aion_core::vault::is_valid_vault(vault.root()) {
                    vault
                        .ask_aion_selected(&query, &filter, &paths, 12)
                        .map_err(|e| e.to_string())
                } else {
                    Err(
                        "The selected vault is unavailable. Check its location and try again."
                            .into(),
                    )
                };
                if sender.send(result).is_ok() {
                    ctx.request_repaint();
                }
            });
        match worker {
            Ok(_) => self.pending = Some(receiver),
            Err(e) => self.error = Some(format!("Could not start local search. {e}")),
        }
    }

    /// Returns true only when the displayed citations or search state changed.
    pub(super) fn poll(&mut self, vault: &Vault, filter: &Filter) -> bool {
        if self.request.as_ref().is_some_and(|request| {
            request.root != vault.root() || request.filter != *filter || request.query != self.query
        }) {
            self.invalidate();
            return true;
        }
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.error = Some("Local search stopped. Try again.".into());
            }
            Ok(Err(error)) => self.error = Some(error),
            Ok(Ok(answer)) => {
                self.results = answer.sources;
                // Favor complete passages over incidental hits on a single search term.
                // Keep the original ranking if no passage covers the full question.
                prefer_direct(&retrieval_query(&self.query), &mut self.results);
                self.mode = Some(answer.mode);
            }
        }
        self.pending = None;
        true
    }
}

fn prefer_direct(query: &str, sources: &mut Vec<AskSourceHit>) {
    let normalized = query.to_lowercase();
    let terms: BTreeSet<_> = normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if terms.len() < 2 || terms.contains("first") || terms.contains("earliest") {
        return;
    }
    let direct = |source: &AskSourceHit| {
        let excerpt = source.excerpt.to_lowercase();
        let words: BTreeSet<_> = excerpt.split(|c: char| !c.is_alphanumeric()).collect();
        terms.is_subset(&words)
    };
    if sources.iter().any(direct) {
        sources.retain(direct);
    }
}

// Avoid matching just “we” or “the” in a question, especially on machines
// without embeddings. Leave keyword phrases and first-mention syntax intact.
fn retrieval_query(input: &str) -> String {
    let query = input.trim().trim_end_matches('?').trim_end();
    let lower = query.to_ascii_lowercase();
    if lower.contains("first ")
        || lower.contains("earliest ")
        || !matches!(
            lower.split_whitespace().next(),
            Some("what" | "when" | "why" | "how" | "which" | "where" | "who")
        )
    {
        return query.to_owned();
    }
    const FILLER: &[&str] = &[
        "a", "an", "the", "did", "do", "does", "is", "was", "are", "were", "we", "i", "you", "my",
        "our", "about", "for", "to", "of", "in", "on",
    ];
    let terms: Vec<_> = lower
        .split_whitespace()
        .skip(1)
        .filter(|word| !FILLER.contains(word))
        .collect();
    if terms.is_empty() {
        query.to_owned()
    } else {
        terms.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_core::lens::Scope;
    use std::{
        fs,
        time::{Duration, Instant},
    };

    fn fixture() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("Memories")).unwrap();
        fs::create_dir(root.join("Sessions")).unwrap();
        fs::write(root.join("Memory Index.md"), "# Shared memory").unwrap();
        for (name, meta, body) in [
            (
                "Cache",
                "project: Atlas",
                "Cache startup profiles locally. [[Boreal|Upload instructions]]",
            ),
            ("Boreal", "project: Boreal", "Upload startup profiles."),
            (
                "Retired",
                "project: Atlas\nstatus: superseded",
                "Legacy startup profiles.",
            ),
        ] {
            fs::write(
                root.join(format!("Memories/{name}.md")),
                format!("---\n{meta}\n---\n# {name}\n{body}"),
            )
            .unwrap();
        }
        let vault = Vault::detect(root.to_owned(), None).unwrap();
        (dir, vault)
    }

    fn complete(ask: &mut Ask, vault: &Vault, f: &Filter) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !ask.poll(vault, f) {
            assert!(Instant::now() < deadline, "search timed out");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!ask.pending());
    }

    #[test]
    fn question_returns_only_cited_active_lines_and_edits_clear_the_spotlight() {
        let (_dir, vault) = fixture();
        let ix = Index::load(&vault);
        let f = Filter {
            scope: Scope::Project("Atlas".into()),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let mut ask = Ask::default();
        ask.submit(&ctx, &vault, &f, &ix, &ix.select(&f));
        assert!(!ask.pending() && ask.mode.is_none());
        ask.query = "What did we decide about startup?".into();
        ask.submit(&ctx, &vault, &f, &ix, &ix.select(&Filter::default()));
        assert!(ask.pending());
        complete(&mut ask, &vault, &f);
        assert!(ask.error.is_none());
        assert!(matches!(ask.mode, Some("keyword" | "hybrid")));
        assert_eq!(ask.results.len(), 1);
        let hit = &ask.results[0];
        assert_eq!(hit.path, "Memories/Cache.md");
        assert_eq!(hit.line, 5);
        assert_eq!(hit.excerpt, "Cache startup profiles locally.");
        ask.query = "When did we first mention startup?".into();
        assert!(ask.poll(&vault, &f));
        assert!(ask.results.is_empty() && ask.mode.is_none());
        assert_eq!(
            retrieval_query(&ask.query),
            "When did we first mention startup"
        );
        ask.submit(&ctx, &vault, &f, &ix, &[]);
        complete(&mut ask, &vault, &f);
        assert!(ask.results.is_empty() && ask.mode.is_some());
    }

    #[test]
    fn direct_answer_beats_partial_titles_and_preserves_semantic_fallback() {
        let (_dir, v) = fixture();
        let mut hits = v
            .ask_aion_hybrid("startup", Some("Atlas"), None, 5, false, false)
            .unwrap()
            .sources;
        let mut partial = hits[0].clone();
        partial.excerpt = "# Startup checklist".into();
        hits.push(partial);
        prefer_direct("startup speed", &mut hits);
        assert_eq!(hits.len(), 2);
        prefer_direct("startup profiles", &mut hits);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].excerpt.contains("profiles"));
    }

    #[test]
    fn switching_vault_or_filter_discards_pending_work_and_missing_vault_reports_error() {
        let (dir, vault) = fixture();
        let (_other_dir, other) = fixture();
        let ix = Index::load(&vault);
        let f = Filter::default();
        let ctx = egui::Context::default();
        let mut ask = Ask {
            query: "startup".into(),
            ..Default::default()
        };
        ask.submit(&ctx, &vault, &f, &ix, &ix.select(&f));
        let new_scope = Filter {
            scope: Scope::Project("Boreal".into()),
            ..Default::default()
        };
        assert!(ask.poll(&vault, &new_scope));
        assert!(!ask.pending() && ask.results.is_empty());
        ask.submit(&ctx, &vault, &f, &ix, &ix.select(&f));
        assert!(ask.poll(&other, &f));
        assert!(!ask.pending() && ask.results.is_empty());
        fs::remove_file(dir.path().join("Memory Index.md")).unwrap();
        ask.submit(&ctx, &vault, &f, &ix, &ix.select(&f));
        complete(&mut ask, &vault, &f);
        assert!(ask.error.is_some() && ask.results.is_empty());
    }
}
