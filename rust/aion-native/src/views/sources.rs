use aion_core::sources::{self, SourceIndex, SourceThreadDetail};
use aion_core::Vault;
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::{self, ThemePalette};

#[derive(Default)]
pub struct SourcesState {
    pub index: Option<SourceIndex>,
    pub selected_thread: Option<SourceThreadDetail>,
    pub search_query: String,
    pub search_hits: Vec<sources::SourceHit>,
    pub searched: bool,
    pub source_filter: String,
    pub show_excluded: bool,
    pub dirty: bool,
}

impl SourcesState {
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub fn open_thread(&mut self, vault: &Vault, id: &str) {
        if let Ok(detail) = sources::read_thread(vault, id) {
            self.selected_thread = Some(detail);
        }
    }

    fn ensure_loaded(&mut self, vault: &Vault) {
        if self.index.is_none() || self.dirty {
            self.index = sources::index(vault).ok();
            self.dirty = false;
        }
    }
}

pub enum SourcesAction {
    ArchiveChanged(String),
    SaveExcerptAsMemory(String),
    Error(String),
}

pub fn show_sources(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    state: &mut SourcesState,
) -> Option<SourcesAction> {
    state.ensure_loaded(vault);
    let mut action = None;

    egui::SidePanel::left("sources_sidebar")
        .show_separator_line(false)
        .exact_width(300.0)
        .frame(Frame::new().inner_margin(Margin::symmetric(26, 22)))
        .show(ctx, |ui| {
            ui.label(RichText::new("Sources").size(26.0).strong().color(pal.text));
            ui.label(
                RichText::new("Kept separate from shared memory notes.")
                    .size(11.5)
                    .color(pal.text_muted),
            );
            ui.add_space(10.0);

            // Add Source buttons
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(13.0, 8.0);
                if ui
                    .add(egui::Button::new(
                        RichText::new("+ File / export")
                            .size(12.0)
                            .color(pal.accent),
                    ))
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Supported", &["txt", "md", "json", "csv", "docx"])
                        .pick_file()
                    {
                        match sources::import_file(vault, &path) {
                            Ok(n) => {
                                state.dirty = true;
                                action = Some(SourcesAction::ArchiveChanged(format!(
                                    "Archived {n} {} from file.",
                                    if n == 1 { "item" } else { "items" }
                                )));
                            }
                            Err(e) => action = Some(SourcesAction::Error(e.to_string())),
                        }
                    }
                }
                if ui
                    .add(egui::Button::new(
                        RichText::new("+ Folder").size(12.0).color(pal.text),
                    ))
                    .clicked()
                {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_title("Scan folder into Sources archive")
                        .pick_folder()
                    {
                        match sources::import_folder(vault, &folder) {
                            Ok(n) => {
                                state.dirty = true;
                                action = Some(SourcesAction::ArchiveChanged(format!(
                                    "Archived {n} files from folder."
                                )));
                            }
                            Err(e) => action = Some(SourcesAction::Error(e.to_string())),
                        }
                    }
                }
                if ui
                    .add(egui::Button::new(
                        RichText::new("+ Git repo").size(12.0).color(pal.text),
                    ))
                    .clicked()
                {
                    if let Some(repo) = rfd::FileDialog::new()
                        .set_title("Select Git repository")
                        .pick_folder()
                    {
                        match sources::import_git_repo(vault, &repo) {
                            Ok(n) => {
                                state.dirty = true;
                                action = Some(SourcesAction::ArchiveChanged(format!(
                                    "Archived {n} commits."
                                )));
                            }
                            Err(e) => action = Some(SourcesAction::Error(e.to_string())),
                        }
                    }
                }
            });

            ui.add_space(10.0);
            ui.add_space(14.0);

            let mut open_thread_id: Option<String> = None;
            if let Some(ref idx) = state.index {
                if !idx.batches.is_empty() {
                    ui.label(
                        RichText::new(format!("Batches ({})", idx.batches.len()))
                            .size(12.0)
                            .strong()
                            .color(pal.text_secondary),
                    );
                    ScrollArea::vertical()
                        .id_salt("src_batches")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            for b in &idx.batches {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [188.0, 20.0],
                                        egui::Label::new(
                                            RichText::new(format!("{} ({})", b.label, b.count))
                                                .size(11.5)
                                                .color(pal.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                    if ui.small_button("🗑").on_hover_text("Delete batch").clicked()
                                    {
                                        match sources::delete_batch(vault, &b.id) {
                                            Ok(()) => {
                                                state.dirty = true;
                                                state.selected_thread = None;
                                                action = Some(SourcesAction::ArchiveChanged(
                                                    format!("Deleted batch {}.", b.label),
                                                ));
                                            }
                                            Err(e) => {
                                                action = Some(SourcesAction::Error(e.to_string()))
                                            }
                                        }
                                    }
                                });
                            }
                        });
                    ui.add_space(14.0);
                }

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if state.show_excluded {
                            format!("Excluded ({})", idx.excluded.len())
                        } else {
                            format!("Threads ({})", idx.threads.len())
                        })
                        .size(12.0)
                        .strong()
                        .color(pal.text_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let toggle = if state.show_excluded {
                            "Active"
                        } else {
                            "Excluded"
                        };
                        if ui.small_button(toggle).clicked() {
                            state.show_excluded = !state.show_excluded;
                        }
                    });
                });

                let list = if state.show_excluded {
                    &idx.excluded
                } else {
                    &idx.threads
                };
                ScrollArea::vertical()
                    .id_salt("src_threads")
                    .show(ui, |ui| {
                        for th in list {
                            if !state.source_filter.is_empty() && th.source != state.source_filter {
                                continue;
                            }
                            let active = state
                                .selected_thread
                                .as_ref()
                                .map(|d| d.id == th.id)
                                .unwrap_or(false);
                            let label = format!("{}\n{} · {} turns", th.title, th.source, th.count);
                            let btn = ui.add_sized(
                                [ui.available_width(), 44.0],
                                egui::Button::new(RichText::new(label).size(11.5).color(
                                    if active {
                                        pal.accent
                                    } else {
                                        pal.text_secondary
                                    },
                                )),
                            );
                            if btn.clicked() {
                                open_thread_id = Some(th.id.clone());
                            }
                        }
                        if list.is_empty() {
                            ui.label(
                                RichText::new("No archived items yet.")
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        }
                    });
            }
            if let Some(tid) = open_thread_id {
                state.open_thread(vault, &tid);
            }
        });

    egui::CentralPanel::default()
        .frame(
            Frame::new().inner_margin(Margin::symmetric(28, 22)),
        )
        .show(ctx, |ui| {
            // Archive search bar
            let mut run = false;
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut state.search_query).frame(false)
                        .hint_text("Search archived conversations, files, and Git commits…")
                        .desired_width((ui.available_width() - 126.0).max(200.0))
                        .margin(Margin::symmetric(12, 8)),
                );
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    run = true;
                }
                if ui
                    .add_sized(
                        [82.0, 34.0],
                        egui::Button::new(
                            RichText::new("Search")
                                .size(12.5)
                                .strong()
                                .color(pal.accent),
                        ),
                    )
                    .clicked()
                {
                    run = true;
                }
            });
            if run {
                state.searched = true;
                let sf = if state.source_filter.is_empty() {
                    None
                } else {
                    Some(state.source_filter.as_str())
                };
                if let Ok(hits) = sources::search(vault, &state.search_query, sf, 40) {
                    state.search_hits = hits;
                }
            }

            ui.add_space(12.0);
            if let Some(detail) = state.selected_thread.clone() {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(
                            RichText::new(&detail.title)
                                .size(20.0)
                                .strong()
                                .color(pal.text),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {} turns  ·  {}",
                                detail.source,
                                detail.turns.len(),
                                detail.created.split('T').next().unwrap_or("")
                            ))
                            .size(12.0)
                            .color(pal.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ex_lbl = if detail.excluded { "Restore" } else { "Exclude" };
                        if ui.button(ex_lbl).clicked() {
                            if let Ok(()) =
                                sources::set_excluded(vault, &detail.id, !detail.excluded)
                            {
                                state.dirty = true;
                                state.open_thread(vault, &detail.id);
                                action = Some(SourcesAction::ArchiveChanged(format!(
                                    "{} thread.",
                                    if detail.excluded { "Restored" } else { "Excluded" }
                                )));
                            }
                        }
                        if state.searched && ui.button("Back to results").clicked() {
                            state.selected_thread = None;
                        }
                    });
                });
                ui.add_space(10.0);
                ScrollArea::vertical().id_salt("src_turns").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    for turn in &detail.turns {
                        let role_label = match turn.role.as_str() {
                            "user" => ("Human", theme::CORE_COLOR),
                            "assistant" => ("AI", theme::ENTITY_COLOR),
                            _ => ("Document", theme::AMBER),
                        };
                        Frame::new().inner_margin(Margin::symmetric(14, 11))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(role_label.0)
                                            .size(11.5)
                                            .strong()
                                            .color(role_label.1),
                                    );
                                    if !turn.author.is_empty() {
                                        ui.label(
                                            RichText::new(&turn.author)
                                                .size(11.5)
                                                .color(pal.text_muted),
                                        );
                                    }
                                    if !turn.sent.is_empty() {
                                        ui.label(
                                            RichText::new(turn.sent.split('T').next().unwrap_or(""))
                                                .size(11.0)
                                                .color(pal.text_muted),
                                        );
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .small_button("Save as memory")
                                            .clicked()
                                        {
                                            let snippet: String =
                                                turn.text.chars().take(500).collect();
                                            action = Some(SourcesAction::SaveExcerptAsMemory(
                                                snippet,
                                            ));
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&turn.text)
                                        .size(13.0)
                                        .color(pal.text_secondary),
                                );
                            });
                    }
                });
            } else if state.searched {
                ui.label(
                    RichText::new(format!("{} search matches", state.search_hits.len()))
                        .size(12.0)
                        .color(pal.text_muted),
                );
                ui.add_space(8.0);
                let mut open_hit_id: Option<String> = None;
                ScrollArea::vertical().id_salt("src_hits").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for hit in &state.search_hits {
                        Frame::new().inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .link(
                                            RichText::new(&hit.title)
                                                .size(13.5)
                                                .strong()
                                                .color(pal.text),
                                        )
                                        .clicked()
                                    {
                                        open_hit_id = Some(hit.id.clone());
                                    }
                                    ui.label(
                                        RichText::new(format!("{} · {}", hit.source, hit.role))
                                            .size(11.0)
                                            .color(pal.accent),
                                    );
                                });
                                ui.label(
                                    RichText::new(&hit.snippet)
                                        .size(12.5)
                                        .color(pal.text_secondary),
                                );
                            });
                    }
                });
                if let Some(tid) = open_hit_id {
                    state.open_thread(vault, &tid);
                }
            } else {
                ui.label(
                    RichText::new(
                        "Import a file, folder, or Git repository on the left — or pick an archived thread to inspect it.\nArchived items also appear as diamond markers on the 3D brain's outer nerve branches.",
                    )
                    .size(13.5)
                    .color(pal.text_muted),
                );
            }
        });

    action
}
