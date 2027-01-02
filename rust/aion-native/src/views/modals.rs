use aion_core::automatic::{self, Candidate, Category};
use aion_core::imports::{self, ImportEntry};
use aion_core::{embeddings, history, Importance, Kind, Vault, VaultMode, VaultSnapshot};
use eframe::egui::{self, Margin, RichText, ScrollArea, TextEdit};

use crate::memory_info::process_ram_mb;
use crate::sculpture::{BrainPalette, CortexState};
use crate::theme::{self, AppTheme, ThemePalette};

pub struct NewMemoryState {
    pub open: bool,
    pub title: String,
    pub content: String,
    pub kind: Kind,
    pub importance: Importance,
    pub project: String,
    pub tags: String,
    pub error: Option<String>,
}

impl Default for NewMemoryState {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            content: String::new(),
            kind: Kind::Core,
            importance: Importance::Medium,
            project: String::new(),
            tags: String::new(),
            error: None,
        }
    }
}

pub fn show_new_memory_modal(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    state: &mut NewMemoryState,
) -> Option<String> {
    if !state.open {
        return None;
    }
    let mut created_path = None;
    let mut close = false;
    let dismissed = dialog(ctx, pal, "New memory", 540.0, |ui| {
        ui.label(RichText::new("Title").size(12.0).color(pal.text_secondary));
        ui.add(
            TextEdit::singleline(&mut state.title)
                .frame(false)
                .hint_text("Short descriptive title")
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 7)),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Type").size(12.0).color(pal.text_secondary));
                ui.horizontal(|ui| {
                    for (lbl, k) in [
                        ("Core", Kind::Core),
                        ("Session", Kind::Episodic),
                        ("Entity", Kind::Entity),
                    ] {
                        let active = state.kind == k;
                        if crate::theme::choice(
                            ui,
                            active,
                            RichText::new(lbl).color(if active {
                                pal.accent
                            } else {
                                pal.text_secondary
                            }),
                        )
                        .clicked()
                        {
                            state.kind = k;
                        }
                    }
                });
            });
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Importance")
                        .size(12.0)
                        .color(pal.text_secondary),
                );
                ui.horizontal(|ui| {
                    for (lbl, imp) in [
                        ("Low", Importance::Low),
                        ("Med", Importance::Medium),
                        ("High", Importance::High),
                    ] {
                        let active = state.importance == imp;
                        if crate::theme::choice(
                            ui,
                            active,
                            RichText::new(lbl).color(if active {
                                theme::AMBER
                            } else {
                                pal.text_secondary
                            }),
                        )
                        .clicked()
                        {
                            state.importance = imp;
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Project")
                        .size(12.0)
                        .color(pal.text_secondary),
                );
                ui.add(
                    TextEdit::singleline(&mut state.project)
                        .frame(false)
                        .hint_text("Optional")
                        .desired_width(180.0)
                        .margin(Margin::symmetric(10, 6)),
                );
            });
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Tags (comma separated)")
                        .size(12.0)
                        .color(pal.text_secondary),
                );
                ui.add(
                    TextEdit::singleline(&mut state.tags)
                        .frame(false)
                        .hint_text("decision, rust")
                        .desired_width(220.0)
                        .margin(Margin::symmetric(10, 6)),
                );
            });
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Content (Markdown)")
                .size(12.0)
                .color(pal.text_secondary),
        );
        ui.add_sized(
            [ui.available_width(), 150.0],
            TextEdit::multiline(&mut state.content)
                .frame(false)
                .hint_text("Write the durable fact, decision, or note body…")
                .margin(Margin::same(10)),
        );

        if let Some(ref err) = state.error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).size(12.0).color(theme::DANGER));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new("Save memory")
                            .size(12.5)
                            .strong()
                            .color(pal.accent),
                    ))
                    .clicked()
                {
                    let tags: Vec<String> = state
                        .tags
                        .split([',', ' '])
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let proj = if state.project.trim().is_empty() {
                        None
                    } else {
                        Some(state.project.trim())
                    };
                    match vault.save_memory(
                        &state.title,
                        &state.content,
                        state.kind,
                        state.importance,
                        &tags,
                        &[],
                        proj,
                    ) {
                        Ok(saved) => {
                            created_path = Some(saved.path);
                            *state = NewMemoryState::default();
                        }
                        Err(e) => state.error = Some(e.to_string()),
                    }
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    });
    if close || dismissed {
        state.open = false;
    }
    created_path
}

pub enum SettingsAction {
    SwitchVaultMode(VaultMode),
    ChooseVaultFolder,
    ChangeTheme(AppTheme),
    ToggleGrouping,
    PrefsChanged,
    Toast(String, bool),
}

#[allow(clippy::too_many_arguments)]
pub fn show_preferences(
    ctx: &egui::Context,
    pal: &ThemePalette,
    open: &mut bool,
    vault: &Vault,
    snap: &VaultSnapshot,
    has_shared: bool,
    has_starter: bool,
    app_theme: AppTheme,
    cortex: &mut CortexState,
    cached_ram_mb: f64,
) -> Option<SettingsAction> {
    if !*open {
        return None;
    }
    let mut action = None;
    let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
        .show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            let width = 680_f32.min(full.width() - 64.);
            let area =
                egui::Rect::from_center_size(full.center(), egui::vec2(width, full.height() - 44.));
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                ui.spacing_mut().button_padding = egui::vec2(12., 7.);
                if ui.button("‹  Back to home").clicked() {
                    close = true;
                }
                ui.add_space(18.);
                ui.label(
                    RichText::new("Preferences")
                        .size(28.)
                        .strong()
                        .color(egui::Color32::WHITE),
                );
                ui.add_space(16.);
                egui::ScrollArea::vertical()
                    .id_salt("full-preferences")
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 8.;

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Memory vault")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Choose folder…").clicked() {
                                        action = Some(SettingsAction::ChooseVaultFolder);
                                    }
                                    if has_starter {
                                        let active = snap.mode == VaultMode::Starter;
                                        if crate::theme::choice(
                                            ui,
                                            active,
                                            RichText::new("Starter").color(if active {
                                                pal.accent
                                            } else {
                                                pal.text_secondary
                                            }),
                                        )
                                        .clicked()
                                            && !active
                                        {
                                            action = Some(SettingsAction::SwitchVaultMode(
                                                VaultMode::Starter,
                                            ));
                                        }
                                    }
                                    if has_shared {
                                        let active = snap.mode == VaultMode::Shared;
                                        if crate::theme::choice(
                                            ui,
                                            active,
                                            RichText::new("Shared").color(if active {
                                                pal.accent
                                            } else {
                                                pal.text_secondary
                                            }),
                                        )
                                        .clicked()
                                            && !active
                                        {
                                            action = Some(SettingsAction::SwitchVaultMode(
                                                VaultMode::Shared,
                                            ));
                                        }
                                    }
                                },
                            );
                        });
                        ui.label(
                            RichText::new(&snap.vault_path)
                                .size(11.0)
                                .monospace()
                                .color(pal.text_muted),
                        );

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Interface theme")
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                        ui.horizontal(|ui| {
                            for t in AppTheme::ALL {
                                let active = app_theme == t;
                                if ui
                                    .add(egui::Button::new(
                                        RichText::new(t.label()).size(12.5).color(if active {
                                            pal.accent
                                        } else {
                                            pal.text_secondary
                                        }),
                                    ))
                                    .clicked()
                                {
                                    action = Some(SettingsAction::ChangeTheme(t));
                                }
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Brain palette")
                                .size(12.0)
                                .color(pal.text_muted),
                        );
                        ui.horizontal(|ui| {
                            for p in BrainPalette::ALL {
                                let active = cortex.palette == p;
                                if ui
                                    .add(egui::Button::new(
                                        RichText::new(p.name()).size(12.5).color(if active {
                                            pal.accent
                                        } else {
                                            pal.text_secondary
                                        }),
                                    ))
                                    .clicked()
                                {
                                    cortex.palette = p;
                                    action = Some(SettingsAction::PrefsChanged);
                                }
                            }
                        });

                        ui.add_space(12.0);
                        if ui
                            .checkbox(&mut cortex.paused, "Pause floating motion (saves CPU/GPU)")
                            .changed()
                        {
                            action = Some(SettingsAction::PrefsChanged);
                        }
                        let mut grouped = cortex.grouped;
                        if ui
                            .checkbox(&mut grouped, "Group related notes by project or tag")
                            .changed()
                        {
                            cortex.grouped = grouped;
                            action = Some(SettingsAction::ToggleGrouping);
                        }

                        if vault.mode() == VaultMode::Shared {
                            let mut auto_on = automatic::is_enabled(vault);
                            if ui
                                .checkbox(
                                    &mut auto_on,
                                    "Smart Auto-Memory (capture_memory & Ctrl+V paste)",
                                )
                                .changed()
                            {
                                match automatic::set_enabled(vault, auto_on) {
                                    Ok(()) => {
                                        let w = if auto_on { "enabled" } else { "paused" };
                                        action = Some(SettingsAction::Toast(
                                            format!("Smart Auto-Memory {w}."),
                                            false,
                                        ));
                                    }
                                    Err(e) => {
                                        action = Some(SettingsAction::Toast(e.to_string(), true))
                                    }
                                }
                            }
                        }

                        let mut hist_on = history::is_enabled(vault);
                        if ui
                            .checkbox(
                                &mut hist_on,
                                "Local Version History (snapshots before edits)",
                            )
                            .changed()
                        {
                            match history::set_enabled(vault, hist_on) {
                                Ok(()) => {
                                    let w = if hist_on { "enabled" } else { "disabled" };
                                    action = Some(SettingsAction::Toast(
                                        format!("Version history {w}."),
                                        false,
                                    ));
                                }
                                Err(e) => action = Some(SettingsAction::Toast(e.to_string(), true)),
                            }
                        }

                        ui.add_space(16.0);
                        let emb_status = if embeddings::is_available() {
                            "Potion 8M Ready (offline)"
                        } else {
                            "Keyword mode (model not installed)"
                        };
                        let ram = if cached_ram_mb > 0.0 {
                            cached_ram_mb
                        } else {
                            process_ram_mb()
                        };
                        ui.label(
                            RichText::new(format!("{:.1} MB RAM  ·  {emb_status}", ram))
                                .size(11.5)
                                .color(pal.accent),
                        );
                        ui.label(
                            RichText::new("Native Rust with wgpu")
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                    });
            });
        });
    if close {
        *open = false;
    }
    action
}

pub fn show_search_palette(
    ctx: &egui::Context,
    pal: &ThemePalette,
    open: &mut bool,
    query: &mut String,
    snap: &VaultSnapshot,
) -> Option<String> {
    if !*open {
        return None;
    }
    let mut picked = None;
    let mut close = false;
    let dismissed = dialog(ctx, pal, "Search memories", 480.0, |ui| {
        let input = ui.add(
            TextEdit::singleline(query)
                .frame(false)
                .hint_text("Type to search notes… (Esc to close)")
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10, 8)),
        );
        input.request_focus();
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        ui.add_space(8.0);
        let q = query.trim().to_lowercase();
        let mut count = 0;
        ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for s in &snap.summaries {
                if !q.is_empty()
                    && !s.display_title.to_lowercase().contains(&q)
                    && !s.path.to_lowercase().contains(&q)
                    && !s.metadata.tags.iter().any(|t| t.contains(&q))
                {
                    continue;
                }
                count += 1;
                if count > 40 {
                    break;
                }
                if ui
                    .add_sized(
                        [ui.available_width(), 34.0],
                        egui::Button::new(
                            RichText::new(format!(
                                "{}  ·  {}",
                                s.display_title,
                                s.metadata.kind.label()
                            ))
                            .size(13.0),
                        ),
                    )
                    .clicked()
                {
                    picked = Some(s.path.clone());
                    close = true;
                }
            }
            if count == 0 {
                ui.label(RichText::new("No matching notes.").color(pal.text_muted));
            }
        });
    });
    if close || dismissed {
        *open = false;
    }
    picked
}

#[derive(Default)]
pub struct HistoryModalState {
    pub open: bool,
    pub path: String,
    pub current_markdown: String,
    pub versions: Vec<history::HistoryEntry>,
    pub selected: usize,
    pub error: Option<String>,
}

impl HistoryModalState {
    pub fn open_for(&mut self, vault: &Vault, path: &str) {
        self.path = path.to_string();
        self.selected = 0;
        self.error = None;
        self.current_markdown = vault
            .read_memory(path)
            .map(|n| n.markdown)
            .unwrap_or_default();
        match history::list_versions(vault, path) {
            Ok(v) => self.versions = v,
            Err(e) => {
                self.versions.clear();
                self.error = Some(e.to_string());
            }
        }
        self.open = true;
    }
}

pub enum HistoryModalAction {
    Restored(String),
    Cleared,
    Error(String),
}

pub fn show_history_modal(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    snap: &VaultSnapshot,
    state: &mut HistoryModalState,
) -> Option<HistoryModalAction> {
    if !state.open {
        return None;
    }
    let mut action = None;
    let mut close = false;
    let enabled = history::is_enabled(vault);

    let dismissed = dialog(ctx, pal, "Version history", 760.0, |ui| {
        // Note picker dropdown so History also works when launched from Tools.
        let mut pick_path: Option<String> = None;
        egui::ComboBox::from_label("Note")
            .width(520.0)
            .selected_text(if state.path.is_empty() {
                "Select a note…"
            } else {
                &state.path
            })
            .show_ui(ui, |ui| {
                for s in &snap.summaries {
                    if crate::theme::choice(ui, state.path == s.path, &s.display_title).clicked() {
                        pick_path = Some(s.path.clone());
                    }
                }
            });
        if let Some(p) = pick_path {
            state.open_for(vault, &p);
        }
        ui.add_space(6.0);

        if !enabled {
            ui.label(
                RichText::new("Version history is currently disabled. Turn it on in Settings.")
                    .color(theme::AMBER),
            );
        } else if let Some(ref err) = state.error {
            ui.label(RichText::new(err).color(theme::DANGER));
        } else if state.versions.is_empty() {
            ui.label(
                RichText::new("No previous snapshots saved for this note yet.")
                    .color(pal.text_muted),
            );
        } else {
            ui.horizontal(|ui| {
                ui.allocate_ui(egui::vec2(170.0, 320.0), |ui| {
                    ScrollArea::vertical().id_salt("hist_list").show(ui, |ui| {
                        for (idx, v) in state.versions.iter().enumerate() {
                            let label = format!(
                                "{}\n{} bytes",
                                v.saved_at.format("%Y-%m-%d %H:%M"),
                                v.bytes
                            );
                            if crate::theme::choice(ui, state.selected == idx, label).clicked() {
                                state.selected = idx;
                            }
                        }
                    });
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Prior snapshot").size(11.5).color(pal.accent));
                    if let Some(sel) = state.versions.get(state.selected) {
                        let mut prior = sel.markdown.clone();
                        ScrollArea::vertical()
                            .id_salt("hist_prior")
                            .max_height(290.0)
                            .show(ui, |ui| {
                                ui.add_sized(
                                    [250.0, 280.0],
                                    TextEdit::multiline(&mut prior)
                                        .frame(false)
                                        .code_editor()
                                        .interactive(false),
                                );
                            });
                    }
                });
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Current note")
                            .size(11.5)
                            .color(pal.text_secondary),
                    );
                    let mut cur = state.current_markdown.clone();
                    ScrollArea::vertical()
                        .id_salt("hist_cur")
                        .max_height(290.0)
                        .show(ui, |ui| {
                            ui.add_sized(
                                [250.0, 280.0],
                                TextEdit::multiline(&mut cur)
                                    .frame(false)
                                    .code_editor()
                                    .interactive(false),
                            );
                        });
                });
            });
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if enabled && !state.versions.is_empty() && ui.button("Clear history").clicked() {
                match history::clear_history(vault, &state.path) {
                    Ok(()) => {
                        state.versions.clear();
                        action = Some(HistoryModalAction::Cleared);
                    }
                    Err(e) => action = Some(HistoryModalAction::Error(e.to_string())),
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if enabled {
                    if let Some(sel) = state.versions.get(state.selected) {
                        if ui
                            .add(egui::Button::new(
                                RichText::new("Restore this version")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent),
                            ))
                            .clicked()
                        {
                            match history::restore_version(vault, &state.path, &sel.revision) {
                                Ok(note) => {
                                    action = Some(HistoryModalAction::Restored(note.path));
                                    close = true;
                                }
                                Err(e) => action = Some(HistoryModalAction::Error(e.to_string())),
                            }
                        }
                    }
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
    });
    if close || dismissed {
        state.open = false;
    }
    action
}

#[derive(Default)]
pub struct ImportModalState {
    pub open: bool,
    pub file_label: String,
    pub entries: Vec<ImportEntry>,
    pub selected: Option<usize>,
    pub title: String,
    pub project: String,
    pub fact: String,
    pub category: Option<Category>,
    pub error: Option<String>,
}

pub enum ImportModalAction {
    Saved(String),
    Error(String),
}

pub fn show_import_modal(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    state: &mut ImportModalState,
) -> Option<ImportModalAction> {
    if !state.open {
        return None;
    }
    let mut action = None;
    let mut close = false;
    let cat = state.category.get_or_insert(Category::Decision);

    let dismissed = dialog(ctx, pal, "Import document or chat export", 680.0, |ui| {
        ui.horizontal(|ui| {
            if ui
                .button("Choose file (TXT, MD, JSON, CSV, DOCX)…")
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Documents & exports", &["txt", "md", "json", "csv", "docx"])
                    .pick_file()
                {
                    state.file_label = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                    state.error = None;
                    state.selected = None;
                    match imports::preview_file(&path) {
                        Ok(list) => state.entries = list,
                        Err(e) => {
                            state.entries.clear();
                            state.error = Some(e.to_string());
                        }
                    }
                }
            }
            if !state.file_label.is_empty() {
                ui.label(RichText::new(&state.file_label).color(pal.accent));
            }
        });
        if let Some(ref err) = state.error {
            ui.label(RichText::new(err).color(theme::DANGER));
        }
        ui.add_space(8.0);

        ScrollArea::vertical().id_salt("imp_entries").max_height(190.0).show(ui, |ui| {
                for (idx, entry) in state.entries.iter().enumerate() {
                    let preview: String = entry.text.chars().take(95).collect();
                    let sel = state.selected == Some(idx);
                    if crate::theme::choice(ui, sel, format!("[{}] {preview}", entry.source))
                        .clicked()
                    {
                        state.selected = Some(idx);
                        state.fact = entry.text.clone();
                        if state.title.is_empty() {
                            state.title = entry.text.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
                        }
                    }
                }
                if state.entries.is_empty() {
                    ui.label(RichText::new("Select a file to preview entries locally. Nothing is saved until you approve one fact.").color(pal.text_muted));
                }
            });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut state.title)
                    .frame(false)
                    .hint_text("Short topic title")
                    .desired_width(240.0),
            );
            ui.add(
                TextEdit::singleline(&mut state.project)
                    .frame(false)
                    .hint_text("Project (optional)")
                    .desired_width(150.0),
            );
            for (lbl, c) in [
                ("Decision", Category::Decision),
                ("Preference", Category::Preference),
                ("Lesson", Category::Lesson),
            ] {
                if crate::theme::choice(ui, *cat == c, lbl).clicked() {
                    *cat = c;
                }
            }
        });
        ui.add_space(6.0);
        ui.add_sized(
            [ui.available_width(), 90.0],
            TextEdit::multiline(&mut state.fact)
                .frame(false)
                .hint_text("Fact to save to Shared memory…"),
        );

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(
                        RichText::new("Approve & save fact")
                            .size(12.5)
                            .strong()
                            .color(pal.accent),
                    ))
                    .clicked()
                {
                    let proj = if state.project.trim().is_empty() {
                        None
                    } else {
                        Some(state.project.trim().to_string())
                    };
                    let cand = Candidate {
                        title: state.title.trim().to_string(),
                        fact: state.fact.trim().to_string(),
                        category: *cat,
                        project: proj,
                        links: vec![],
                        previous_fact: None,
                        decision: None,
                        next_step: None,
                        open_questions: None,
                        outputs: None,
                    };
                    match automatic::capture(vault, &cand, Some("Import")) {
                        Ok(res) => {
                            action = Some(ImportModalAction::Saved(format!(
                                "Import: {:?}",
                                res.status
                            )));
                            if matches!(
                                res.status,
                                aion_core::CaptureStatus::Created
                                    | aion_core::CaptureStatus::Updated
                            ) {
                                close = true;
                            }
                        }
                        Err(e) => action = Some(ImportModalAction::Error(e.to_string())),
                    }
                }
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
    });
    if close || dismissed {
        state.open = false;
    }
    action
}

/// Render dialogs on a dedicated sky so underlying page text cannot bleed through.
fn dialog(
    ctx: &egui::Context,
    pal: &ThemePalette,
    title: &str,
    width: f32,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let screen = ctx.screen_rect();
    let mut close = false;
    let id = egui::Id::new(title);
    let modal = egui::Modal::new(id)
        .area(egui::Modal::default_area(id).default_size(egui::vec2(width, screen.height() - 48.)))
        .frame(egui::Frame::NONE)
        .backdrop_color(pal.map_bg)
        .show(ctx, |ui| {
            theme::star_field(&ctx.layer_painter(ui.layer_id()), screen, pal, 0., 0.);
            ui.set_width(width.min(screen.width() - 48.));
            ui.set_max_height(screen.height() - 48.);
            ui.horizontal(|ui| {
                ui.heading(RichText::new(title).size(25.).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui
                        .button(
                            RichText::new("\u{00D7}")
                                .size(24.)
                                .color(pal.text_secondary),
                        )
                        .on_hover_text("Close")
                        .clicked();
                });
            });
            ui.add_space(14.);
            egui::ScrollArea::vertical()
                .id_salt("dialog_body")
                .auto_shrink([false, true])
                .max_height((screen.height() - 120.).max(180.))
                .show(ui, body);
        });
    close || modal.should_close()
}
