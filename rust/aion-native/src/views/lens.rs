//! One selection for the graph, keyboard list, local citations and reviewed export.
mod ask;
mod canvas;
mod galaxy;
mod inspector;
mod settings;
pub use settings::Preference;
mod travel;
mod workspace;

use crate::{
    sculpture::PlacedNode,
    theme::{self, ThemePalette},
};
use aion_core::{
    lens::{Filter, Index, Scope},
    Vault, VaultSnapshot,
};
use eframe::egui::{self, vec2, Align, Context, Frame, Layout, Margin, RichText, ScrollArea};
use std::collections::{BTreeMap, BTreeSet};

pub enum Action {
    Original(String),
    Navigate(super::AppView),
    New,
    Import,
    History,
    Changed,
    Copied,
    Preference(Preference),
    Reduced(bool),
}

#[derive(Default)]
pub struct Lens {
    index: Option<Index>,
    filter: Filter,
    scene: galaxy::Scene,
    selected: Option<String>,
    focus_query: bool,
    cursor: Option<usize>,
    preview: Option<String>,
    previous: Option<Filter>,
    ids: Vec<usize>,
    total: usize,
    counts: BTreeMap<String, usize>,
    scope_ids: Vec<usize>,
    recent: Vec<usize>,
    anchor: Option<String>,
    ask: ask::Ask,
    focus_ask: bool,
    hub: settings::Hub,
    highlighted: Option<BTreeSet<String>>,
    blocked: bool,
    travel: travel::Travel,
    traveling: bool,
    time_dirty: bool,
    previous_grouping: bool,
}

fn memory_count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "memory" } else { "memories" })
}

fn scope_label(scope: &Scope) -> String {
    match scope {
        Scope::Project(p) => format!("Project · {p}"),
        _ => scope.label().to_owned(),
    }
}

impl Lens {
    pub fn new(routes: crate::nerve_routes::Bundle, reduced: bool) -> Self {
        let mut lens = Self::default();
        lens.scene.routes = Some(routes);
        lens.scene.reduced = reduced;
        lens
    }
    pub fn reset_vault(&mut self) {
        let routes = self.scene.routes.take();
        let reduced = self.scene.reduced;
        *self = Self::default();
        self.scene.routes = routes;
        self.scene.reduced = reduced;
    }
    pub fn brain_preferences(&mut self, cortex: &crate::sculpture::CortexState) {
        self.scene.brain.palette = cortex.palette;
        self.scene.brain.paused = cortex.paused;
        if self.scene.brain.grouped != cortex.grouped {
            self.scene.brain.grouped = cortex.grouped;
            self.previous = None;
        }
    }
    pub fn block_input(&mut self, blocked: bool) {
        self.blocked = blocked;
    }
    pub fn focus_search(&mut self) {
        self.focus_query = true;
        self.preview = None;
    }
    pub fn project(&mut self, name: String) {
        self.switch_scope(Scope::Project(name));
    }
    fn switch_scope(&mut self, scope: Scope) {
        self.filter = Filter {
            scope,
            ..Default::default()
        };
        self.selected = None;

        self.scene.reset();
        self.highlighted = None;
        self.traveling = self.scene.form == galaxy::Form::Timeline;
        self.travel = travel::Travel::default();
        self.ask.clear();
        self.previous = None;
        self.time_dirty = true;
        self.anchor = None;
        self.preview = None;
    }
    pub fn invalidate(&mut self) {
        self.index = None;
        self.previous = None;
        self.preview = None;
        self.anchor = None;
        self.ask.invalidate();
        self.travel.pause();
        self.time_dirty = true;
    }

    fn refresh(&mut self, snapshot: &VaultSnapshot, placed: &[PlacedNode]) {
        let ix = self.index.as_ref().unwrap();
        let regroup = self.previous_grouping != self.scene.by_assistant;
        if !regroup && self.previous.as_ref() == Some(&self.filter) {
            return;
        }
        if let Scope::Project(p) = &self.filter.scope {
            let key = p.to_lowercase();
            if let Some(scope) = ix
                .scopes
                .iter()
                .find(|s| matches!(s,Scope::Project(n) if n.to_lowercase()==key))
            {
                self.filter.scope = scope.clone();
            }
        }
        let rebuild = self
            .previous
            .as_ref()
            .is_none_or(|f| f.scope != self.filter.scope || f.omitted != self.filter.omitted);
        if rebuild {
            self.scope_ids = ix.select(&Filter {
                scope: self.filter.scope.clone(),
                omitted: self.filter.omitted.clone(),
                ..Default::default()
            });
            self.time_dirty = true;
        }
        if rebuild || regroup {
            self.scene
                .rebuild(ix, &self.scope_ids, snapshot, placed, None);
            if !self.time_dirty {
                self.scene.sync_history(&self.travel, self.traveling);
            }
            self.previous_grouping = self.scene.by_assistant;
        }
        if self.previous.as_ref() != Some(&self.filter) {
            // Omitting a neighbor must never broaden focus into a whole project.
            if self.previous.as_ref().is_none_or(|old| {
                old.scope != self.filter.scope
                    || old.domain != self.filter.domain
                    || old.query != self.filter.query
            }) {
                self.anchor = None;
            }
            self.ask.invalidate();
        }
        self.previous = Some(self.filter.clone());
        self.sync_selection();
    }

    // Narrow membership only within the indexed scope. Out-of-scope and omitted
    // paths never enter the scene, even as dimmed geometry or neighbor links.
    fn sync_selection(&mut self) {
        self.preview = None;
        self.cursor = None;
        self.scene.list_hover = None;
        let ix = self.index.as_ref().unwrap();
        let dated = self.traveling && !self.time_dirty;
        let visible =
            |id: &usize| !dated || self.travel.visible().contains(&ix.entries[*id].note.path);
        let mut all = self.filter.clone();
        all.domain = None;
        self.recent = ix.select(&all).into_iter().filter(visible).collect();
        self.total = self.recent.len();
        self.counts.clear();
        for &id in &self.recent {
            for domain in &ix.entries[id].domains {
                *self.counts.entry(domain.clone()).or_default() += 1;
            }
        }
        self.ids = ix
            .select(&self.filter)
            .into_iter()
            .filter(visible)
            .collect();
        if let Some(path) = &self.anchor {
            let mut connected: BTreeSet<_> = self
                .scene
                .neighbors_of(path)
                .into_iter()
                .map(|n| n.path.as_str())
                .collect();
            connected.insert(path);
            self.ids
                .retain(|&id| connected.contains(ix.entries[id].note.path.as_str()));
        }
        if let Some(set) = &self.highlighted {
            self.ids
                .retain(|&id| set.contains(&ix.entries[id].note.path));
        }
        if self.ask.mode.is_some() {
            let rank: BTreeMap<_, _> = self
                .ask
                .results
                .iter()
                .enumerate()
                .map(|(i, s)| (s.path.as_str(), i))
                .collect();
            self.ids
                .retain(|&id| rank.contains_key(ix.entries[id].note.path.as_str()));
            self.ids
                .sort_by_key(|&id| rank[ix.entries[id].note.path.as_str()]);
        }
        self.recent.clone_from(&self.ids);
        if !dated {
            self.recent.retain(|&id| {
                let e = &ix.entries[id];
                e.updated.or(e.created).is_some()
            });
        }
        self.recent.sort_by(|&a, &b| {
            let a = &ix.entries[a];
            let b = &ix.entries[b];
            b.updated
                .or(b.created)
                .cmp(&a.updated.or(a.created))
                .then_with(|| b.note.mtime_ms.cmp(&a.note.mtime_ms))
        });
        if !self
            .ids
            .iter()
            .any(|&i| Some(&ix.entries[i].note.path) == self.selected.as_ref())
        {
            self.selected = None;
        }
        self.scene.activity.clear();
        if dated {
            self.scene.activity.clone_from(self.travel.changed());
        }
        self.scene.visible = dated.then(|| self.travel.visible().clone());
        self.scene.spotlight = self.focused().then(|| self.paths());
    }
    fn focused(&self) -> bool {
        self.highlighted.is_some()
            || self.anchor.is_some()
            || self.filter.domain.is_some()
            || !self.filter.query.trim().is_empty()
            || self.ask.mode.is_some()
    }
    fn paths(&self) -> BTreeSet<String> {
        let ix = self.index.as_ref().unwrap();
        self.ids
            .iter()
            .map(|&id| ix.entries[id].note.path.clone())
            .collect()
    }
    fn reset_focus(&mut self) {
        self.highlighted = None;
        self.filter.domain = None;
        self.filter.query.clear();
        self.selected = None;
        self.anchor = None;
        self.ask.clear();

        self.sync_selection();
    }
    fn focus_on(&mut self, path: String) {
        self.highlighted = None;
        self.ask.clear();
        self.filter.domain = None;
        self.filter.query.clear();
        self.previous = Some(self.filter.clone());
        self.anchor = Some(path);
        self.sync_selection();
    }
    fn view_note(&mut self, path: String) {
        self.selected = Some(path);

        self.scene.list_hover = None;
        self.cursor = None;
        self.travel.pause();
    }
    fn time_changed(&mut self) {
        self.ask.invalidate();
        self.sync_selection();
    }
    fn tick(&mut self, ctx: &Context, vault: &Vault, paused: bool) {
        if self.traveling && self.time_dirty {
            self.travel
                .rebuild(vault, self.index.as_ref().unwrap(), &self.scope_ids);
            self.scene.sync_history(&self.travel, self.traveling);
            self.time_dirty = false;
            self.time_changed();
        }
        if paused {
            self.travel.pause();
        }
        if self.traveling && self.travel.playing() {
            if self.travel.tick(ctx.input(|i| i.time)) {
                self.time_changed();
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.ask.poll(vault, &self.filter) {
            self.sync_selection();

            self.selected = match self.ask.results.as_slice() {
                [only] if self.ids.len() == 1 => Some(only.path.clone()),
                _ => None,
            };
        }
    }
    fn keyboard(&mut self, ctx: &Context, open: &mut Option<String>) -> bool {
        let mut jump = false;
        if !ctx.wants_keyboard_input() && !self.blocked && self.preview.is_none() {
            let (prev, next, enter, back) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            if back {
                if self.selected.take().is_none() {
                    self.reset_focus();
                }
                return false;
            }
            if self.ids.is_empty() {
                return false;
            }
            if prev || next {
                self.scene.list_hover = None;
                let last = self.ids.len() - 1;
                self.cursor = Some(match self.cursor {
                    None => {
                        if prev {
                            last
                        } else {
                            0
                        }
                    }
                    Some(i) => {
                        if prev {
                            i.saturating_sub(1)
                        } else {
                            (i + 1).min(last)
                        }
                    }
                });
                jump = true;
                self.selected = None;
            }
            if enter {
                if let Some(i) = self.cursor {
                    *open = Some(
                        self.index.as_ref().unwrap().entries[self.ids[i]]
                            .note
                            .path
                            .clone(),
                    );
                }
            }
        }
        jump
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::AppTheme;
    use eframe::egui::{pos2, vec2, RawInput, Rect, Shape};

    fn vault() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for d in ["Memories", "Sessions"] {
            std::fs::create_dir(root.join(d)).unwrap();
        }
        std::fs::write(root.join("Memory Index.md"), "# Shared memory").unwrap();
        for (name, project, tag, body) in [
            (
                "Print",
                "Atlas",
                "ui",
                "[[Layout]] [[External]] [[Retired]]",
            ),
            ("Layout", "Atlas", "design", "[[Print]]"),
            ("External", "Boreal", "backend", "BETAONLY"),
            ("Retired", "Atlas", "superseded", "RETIREDONLY"),
            ("Review", "Atlas", "rules", "Check margins."),
        ] {
            std::fs::write(
                root.join(format!("Memories/{name}.md")),
                format!("---\nproject: {project}\ntags: [{tag}]\n---\n# {name}\n\n{body}"),
            )
            .unwrap();
        }
        let vault = Vault::detect(root.to_owned(), None).unwrap();
        (dir, vault)
    }

    #[test]
    fn resolved_threads_follow_exact_lens_membership() {
        let (_dir, v) = vault();
        let snapshot = v.snapshot();
        let mut lens = Lens {
            index: Some(Index::load(&v)),
            ..Default::default()
        };
        lens.project("Atlas".into());
        lens.refresh(&snapshot, &[]);
        let print = "Memories/Print.md";
        let related = lens.scene.related(print);
        assert_eq!(related.len(), 1);
        assert_eq!(related[0].path, "Memories/Layout.md");
        assert!(lens.scene.related("Memories/Review.md").is_empty());
        lens.preview = lens.index.as_ref().unwrap().preview(&lens.filter);
        assert_eq!(lens.ids.len(), 3);
        lens.filter.omitted.insert(related[0].path.clone());
        lens.refresh(&snapshot, &[]);
        assert!(lens.scene.related(print).is_empty());
        assert!(lens.preview.is_none());
        assert_eq!(lens.ids.len(), 2);
        lens.project("Missing".into());
        lens.refresh(&snapshot, &[]);
        assert!(lens.ids.is_empty());
    }

    #[test]
    fn keyboard_selection_clears_hover_and_escape_returns_to_results() {
        use egui::{Event, Key};
        let (_dir, v) = vault();
        let snapshot = v.snapshot();
        let ctx = Context::default();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        let draw = |lens: &mut Lens, key: Option<Key>| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1280., 760.))),
                ..Default::default()
            };
            if let Some(key) = key {
                for pressed in [true, false] {
                    input.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    });
                }
            }
            let _ = ctx.run(input, |ctx| {
                lens.show(ctx, &AppTheme::Night.palette(), &v, &snapshot, &[], true);
            });
        };
        draw(&mut lens, None);
        lens.scene.list_hover = Some("Memories/Review.md".into());
        draw(&mut lens, Some(Key::ArrowDown));
        assert_eq!(lens.cursor, Some(0));
        assert!(lens.scene.list_hover.is_none());
        let path = lens.index.as_ref().unwrap().entries[lens.ids[0]]
            .note
            .path
            .clone();
        draw(&mut lens, Some(Key::Enter));
        assert_eq!(lens.selected.as_ref(), Some(&path));
        assert!(lens.scene.list_hover.is_none());
        draw(&mut lens, Some(Key::Escape));
        assert!(lens.selected.is_none());
    }

    #[test]
    fn clipboard_uses_reviewed_bytes_and_refuses_a_changed_vault() {
        let (_dir, v) = vault();
        let snapshot = v.snapshot();
        let ctx = Context::default();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        let mut draw = |events: Vec<egui::Event>| {
            let mut act = None;
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1024., 700.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    act = lens.show(ctx, &AppTheme::Night.palette(), &v, &snapshot, &[], true);
                },
            );
            (output, act, lens.preview.clone())
        };
        let click = |frame: &egui::FullOutput, label: &str| {
            let pos = frame
                .shapes
                .iter()
                .find_map(|item| match &item.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.galley.rect.translate(t.pos.to_vec2()).center())
                    }
                    _ => None,
                })
                .expect("control is visible");
            let mut events = vec![egui::Event::PointerMoved(pos)];
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                });
            }
            events
        };
        draw(vec![]);
        let (frame, _, _) = draw(vec![]);
        let (review, _, preview) = draw(click(&frame, "Review context"));
        assert!(review.platform_output.commands.is_empty());
        let preview = preview.expect("ready for review");
        assert!(preview.contains("Check margins.") && !preview.contains("BETAONLY"));
        let (frame, _, _) = draw(vec![]);
        let (copied, action, _) = draw(click(&frame, "Copy reviewed context"));
        assert!(matches!(action, Some(Action::Copied)));
        assert!(copied
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,egui::OutputCommand::CopyText(t) if t==&preview)));
        std::fs::write(
            v.root().join("Memories/Review.md"),
            "---\nproject: Boreal\n---\nChanged project.",
        )
        .unwrap();
        let (stale, action, _) = draw(click(&frame, "Copy reviewed context"));
        assert!(matches!(action, Some(Action::Changed)));
        assert!(!stale
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c, egui::OutputCommand::CopyText(_))));
    }

    #[test]
    fn scoped_results_and_preview_fit_small_and_large_windows() {
        let (_dir, v) = vault();
        let snapshot = v.snapshot();
        for width in [760., 1024., 1036., 1280., 1536.] {
            let ctx = Context::default();
            crate::theme::load_fonts(&ctx);
            crate::theme::apply_theme(&ctx, AppTheme::Night);
            let pal = AppTheme::Night.palette();
            let mut lens = Lens::default();
            lens.project("atlas".into());
            for mode in 0..4 {
                if mode == 1 {
                    lens.selected = Some("Memories/Print.md".into());
                }
                if mode == 2 {
                    lens.preview = lens.index.as_ref().unwrap().preview(&lens.filter);
                }
                if mode == 3 {
                    lens.focus_search();
                }
                let mut labels = Vec::new();
                for _ in 0..2 {
                    let frame = ctx.run(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 560.))),
                            ..Default::default()
                        },
                        |ctx| {
                            crate::views::topbar::show_topbar(
                                ctx,
                                &pal,
                                crate::views::AppView::Lens,
                                snapshot.mode,
                                false,
                            );
                            lens.show(ctx, &pal, &v, &snapshot, &[], true);
                        },
                    );
                    labels.clear();
                    for item in frame.shapes {
                        if let Shape::Text(text) = item.shape {
                            let value = text.galley.text();
                            assert!(
                                !value.contains("External") && !value.contains("Retired"),
                                "unexpected label {value}"
                            );
                            if item
                                .clip_rect
                                .expand(1.)
                                .contains_rect(text.galley.rect.translate(text.pos.to_vec2()))
                            {
                                labels.push(value.to_string());
                            }
                        }
                    }
                }
                for label in [
                    "Context Lens",
                    match mode {
                        // Search closes the preview but keeps a matching detail open.
                        1 | 3 => "‹  Back to results",
                        2 => "Back to map",
                        _ => "Omit",
                    },
                    match mode {
                        1 => "Review context",
                        2 => "Copy reviewed context",
                        _ => "Review context",
                    },
                ] {
                    assert!(
                        labels.iter().any(|s| s == label),
                        "missing {label} at {width} in {labels:?}"
                    );
                }
                if mode == 3 {
                    assert!(lens.preview.is_none());
                    assert!(!labels.iter().any(|s| s == "# Print"));
                }
            }
        }
    }
}

#[cfg(test)]
mod workflow_tests {
    use super::*;
    use std::fs;

    fn notes() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for folder in ["Memories", "Sessions"] {
            fs::create_dir(root.join(folder)).unwrap();
        }
        fs::write(root.join("Memory Index.md"), "# Shared memory").unwrap();
        for (name, project, date, status, body) in [
            (
                "Proof",
                "Atlas",
                "2026-01-03",
                "active",
                "Marginproof 14 mm. [[Printer]] [[Elsewhere]] [[Old]]",
            ),
            ("Printer", "Atlas", "2026-01-02", "active", "Use A4."),
            (
                "Other",
                "Atlas",
                "2026-01-01",
                "active",
                "Unrelated pipeline.",
            ),
            (
                "Elsewhere",
                "Boreal",
                "2026-01-06",
                "active",
                "Marginproof 99 mm.",
            ),
            (
                "Old",
                "Atlas",
                "2026-01-01",
                "superseded",
                "Marginproof 55 mm.",
            ),
            ("Invalid", "Undated", "2026-01-0💡", "active", "No dates."),
        ] {
            fs::write(root.join(format!("Memories/{name}.md")),format!("---\nproject: {project}\ncreated: {date}\nupdated: {date}\ntags: [design]\nstatus: {status}\n---\n# {name}\n\n{body}")).unwrap();
        }
        let v = Vault::detect(root.to_owned(), None).unwrap();
        (dir, v)
    }

    #[test]
    fn accessible_controls_name_the_scope_and_recorded_days_without_other_projects() {
        let (_dir, vault) = notes();
        let snapshot = vault.snapshot();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let palette = crate::theme::AppTheme::Night.palette();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        for traveling in [false, true] {
            lens.traveling = traveling;
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(1280., 720.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    lens.show(ctx, &palette, &vault, &snapshot, &[], true);
                },
            );
            let tree = frame.platform_output.accesskit_update.unwrap();
            let names: Vec<_> = tree
                .nodes
                .iter()
                .filter_map(|(_, node)| node.label())
                .collect();
            for label in [
                "Context scope, Project · Atlas",
                "Filter by task or text",
                "Ask Aion about these memories",
            ] {
                assert!(names.contains(&label), "{label} missing in {names:?}");
            }
            assert!(!names
                .iter()
                .any(|s| s.contains("Elsewhere") || s.contains("Boreal")));
            if traveling {
                for label in [
                    "From 2026-01-01",
                    "To 2026-01-03",
                    "Recorded day, 2026-01-03",
                    "Previous recorded day",
                    "Next recorded day",
                ] {
                    assert!(names.contains(&label), "{label} missing in {names:?}");
                }
            } else {
                assert!(names.contains(&"Omit Proof"), "{names:?}");
            }
        }
    }

    #[test]
    fn undated_note_is_searchable_without_reporting_file_time_as_activity() {
        let (_dir, v) = notes();
        let mut lens = Lens::default();
        lens.project("Undated".into());
        lens.index = Some(Index::load(&v));
        lens.refresh(&v.snapshot(), &[]);
        assert_eq!(lens.ids.len(), 1);
        assert!(lens.recent.is_empty());
        let preview = lens.index.as_ref().unwrap().preview(&lens.filter).unwrap();
        assert!(preview.contains(" · Undated · "));
        assert!(preview.contains("No dates."));
    }

    #[test]
    fn graph_neighbors_and_review_share_a_scoped_allowlist_even_after_omit() {
        let (_dir, v) = notes();
        let snap = v.snapshot();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        lens.index = Some(Index::load(&v));
        lens.refresh(&snap, &[]);
        lens.focus_on("Memories/Proof.md".into());
        assert_eq!(lens.scene.spotlight, Some(lens.paths()));
        assert_eq!(lens.ids.len(), 2);
        assert_eq!(lens.scope_ids.len(), 3);
        let preview = |lens: &Lens| {
            lens.index
                .as_ref()
                .unwrap()
                .preview_paths(&lens.filter, &lens.paths())
                .unwrap()
        };
        let s = preview(&lens);
        assert!(s.contains("14 mm") && s.contains("A4"));
        for hidden in ["99 mm", "55 mm", "Unrelated", "Elsewhere", "Old"] {
            assert!(!s.contains(hidden));
        }
        lens.filter.omitted.insert("Memories/Printer.md".into());
        lens.refresh(&snap, &[]);
        assert_eq!(lens.ids.len(), 1);
        assert!(!preview(&lens).contains("A4"));
        lens.reset_focus();
        assert!(lens.scene.spotlight.is_none());
        assert_eq!(lens.ids.len(), 2);
    }

    #[test]
    fn time_scrub_clears_future_detail_and_scoped_ask_never_survives_switch() {
        let (_dir, v) = notes();
        let snap = v.snapshot();
        let ctx = Context::default();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        lens.index = Some(Index::load(&v));
        lens.refresh(&snap, &[]);
        lens.traveling = true;
        lens.tick(&ctx, &v, false);
        assert_eq!(lens.travel.days().len(), 3);
        lens.view_note("Memories/Proof.md".into());
        lens.travel.seek(0);
        lens.time_changed();
        assert!(lens.selected.is_none());
        assert_eq!(lens.ids.len(), 1);
        assert_eq!(lens.scene.visible, Some(lens.paths()));
        lens.travel.seek(2);
        lens.time_changed();
        lens.ask.query = "What is marginproof?".into();
        lens.ask.submit(
            &ctx,
            &v,
            &lens.filter,
            lens.index.as_ref().unwrap(),
            &lens.ids,
        );
        let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while lens.ask.pending() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
            lens.tick(&ctx, &v, false);
        }
        assert!(lens.ask.mode.is_some());
        assert!(lens.ask.results.iter().any(|r| r.excerpt.contains("14 mm")));
        assert_eq!(
            lens.scene.spotlight,
            Some(lens.ask.results.iter().map(|s| s.path.clone()).collect())
        );
        lens.project("Undated".into());
        lens.refresh(&snap, &[]);
        assert!(lens.ask.results.is_empty() && lens.scene.spotlight.is_none());
        lens.traveling = true;
        lens.tick(&ctx, &v, false);
        assert!(lens.travel.days().is_empty() && lens.ids.is_empty());
        assert!(lens.travel.notice().contains("No dated activity"));
        lens.project("Boreal".into());
        lens.refresh(&snap, &[]);
        assert_eq!(
            lens.paths(),
            BTreeSet::from(["Memories/Elsewhere.md".into()])
        );
    }
}
