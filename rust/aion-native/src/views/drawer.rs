use aion_core::{related_with_suggestions, Note, RelatedWithSuggestions, Vault};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::{self, ThemePalette};

#[derive(Default)]
pub struct DrawerState {
    pub open: bool,
    pub note: Option<Note>,
    pub related: Option<RelatedWithSuggestions>,
    pub editing: bool,
    pub edit_body: String,
    pub status: Option<String>,
}

impl DrawerState {
    pub fn open_note(&mut self, vault: &Vault, path: &str) {
        match vault.read_memory(path) {
            Ok(note) => {
                self.edit_body = note.content.clone();
                self.related = Some(related_with_suggestions(vault, path, 6));
                self.note = Some(note);
                self.editing = false;
                self.status = None;
                self.open = true;
            }
            Err(e) => {
                self.status = Some(e.to_string());
                self.open = true;
            }
        }
    }
}

pub enum DrawerAction {
    OpenNote(String),
    ShowOnMap(String),
    OpenHistory(String),
    Saved,
}

pub fn show_drawer(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    state: &mut DrawerState,
) -> Option<DrawerAction> {
    if !state.open {
        return None;
    }
    let mut action = None;
    egui::SidePanel::right("note_drawer")
        .show_separator_line(false)
        .resizable(true)
        .default_width(440.0)
        .width_range(340.0..=720.0)
        .frame(Frame::new().inner_margin(Margin::symmetric(20, 18)))
        .show(ctx, |ui| {
            let Some(note) = state.note.clone() else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Note").strong().color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("×").clicked() {
                            state.open = false;
                        }
                    });
                });
                if let Some(ref err) = state.status {
                    ui.label(RichText::new(err).color(theme::DANGER));
                }
                return;
            };

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(note.metadata.kind.label())
                        .size(11.5)
                        .strong()
                        .color(theme::kind_color(note.metadata.kind)),
                );
                if let Some(ref p) = note.project {
                    ui.label(
                        RichText::new(format!("· {p}"))
                            .size(11.5)
                            .color(theme::AMBER),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new("×").size(16.0).color(pal.text_secondary),
                        ))
                        .clicked()
                    {
                        state.open = false;
                    }
                    if ui
                        .add(egui::Button::new(
                            RichText::new("Map").size(11.5).color(pal.accent),
                        ))
                        .clicked()
                    {
                        action = Some(DrawerAction::ShowOnMap(note.path.clone()));
                    }
                    if !aion_core::OVERVIEWS.contains(&note.path.as_str())
                        && ui
                            .add(egui::Button::new(
                                RichText::new("History")
                                    .size(11.5)
                                    .color(pal.text_secondary),
                            ))
                            .clicked()
                    {
                        action = Some(DrawerAction::OpenHistory(note.path.clone()));
                    }
                    let toggle_label = if state.editing { "Preview" } else { "Edit" };
                    if ui
                        .add(egui::Button::new(
                            RichText::new(toggle_label).size(11.5).color(pal.text),
                        ))
                        .clicked()
                    {
                        state.editing = !state.editing;
                        if state.editing {
                            state.edit_body = note.content.clone();
                        }
                    }
                });
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(&note.display_title)
                    .size(20.0)
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new(&note.path)
                    .size(11.0)
                    .monospace()
                    .color(pal.text_muted),
            );
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(
                    RichText::new(format!("Updated {}", note.metadata.updated))
                        .size(11.5)
                        .color(pal.text_muted),
                );
                if let Some(ref a) = note.assistant {
                    ui.label(
                        RichText::new(format!("by {a}"))
                            .size(11.5)
                            .color(pal.text_secondary),
                    );
                }
                for t in &note.metadata.tags {
                    ui.label(RichText::new(format!("#{t}")).size(11.0).color(pal.accent));
                }
            });

            ui.add_space(14.0);

            if state.editing {
                ScrollArea::vertical()
                    .max_height((ui.available_height() - 56.0).max(160.0))
                    .show(ui, |ui| {
                        ui.add_sized(
                            [ui.available_width(), 280.0],
                            TextEdit::multiline(&mut state.edit_body)
                                .frame(false)
                                .code_editor()
                                .margin(Margin::same(10)),
                        );
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            RichText::new("Save changes")
                                .size(12.5)
                                .strong()
                                .color(pal.accent),
                        ))
                        .clicked()
                    {
                        match vault.update_note_body(&note.path, &state.edit_body) {
                            Ok(updated) => {
                                state.related =
                                    Some(related_with_suggestions(vault, &updated.path, 6));
                                state.note = Some(updated);
                                state.editing = false;
                                state.status = Some("Saved.".into());
                                action = Some(DrawerAction::Saved);
                            }
                            Err(e) => state.status = Some(format!("Error: {e}")),
                        }
                    }
                    if let Some(ref msg) = state.status {
                        ui.label(RichText::new(msg).size(12.0).color(pal.accent));
                    }
                });
            } else {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.label(
                        RichText::new(&note.content)
                            .size(13.5)
                            .color(pal.text_secondary),
                    );
                    if let Some(ref rel) = state.related {
                        if !rel.outgoing.is_empty()
                            || !rel.backlinks.is_empty()
                            || !rel.suggestions.is_empty()
                        {
                            ui.add_space(16.0);
                            ui.add_space(14.0);
                        }
                        if !rel.outgoing.is_empty() {
                            ui.label(
                                RichText::new("Outgoing links")
                                    .size(12.0)
                                    .strong()
                                    .color(pal.text),
                            );
                            for target in &rel.outgoing {
                                if ui.link(target).clicked() {
                                    action = Some(DrawerAction::OpenNote(target.clone()));
                                }
                            }
                        }
                        if !rel.backlinks.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Backlinks")
                                    .size(12.0)
                                    .strong()
                                    .color(pal.text),
                            );
                            for src in &rel.backlinks {
                                if ui.link(src).clicked() {
                                    action = Some(DrawerAction::OpenNote(src.clone()));
                                }
                            }
                        }
                        if !rel.suggestions.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Suggested connections")
                                    .size(12.0)
                                    .strong()
                                    .color(pal.accent),
                            );
                            for s in &rel.suggestions {
                                if ui
                                    .link(format!("{}  ({})", s.title, s.reasons.join(", ")))
                                    .clicked()
                                {
                                    action = Some(DrawerAction::OpenNote(s.path.clone()));
                                }
                            }
                        }
                    }
                });
            }
        });
    action
}
