use aion_core::{Vault, VaultSnapshot};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::ThemePalette;

#[derive(Default)]
pub struct ProfileState {
    pub selected: Option<String>,
    pub buffer: String,
    pub status: Option<String>,
}

pub fn show_profile(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    snap: &VaultSnapshot,
    state: &mut ProfileState,
) {
    if state.selected.is_none() {
        if let Some(first) = snap.overviews.first() {
            state.selected = Some(first.clone());
            if let Ok(note) = vault.read_memory(first) {
                state.buffer = note.markdown;
            }
        }
    }

    egui::SidePanel::left("profile_sidebar")
        .show_separator_line(false)
        .exact_width(240.0)
        .frame(Frame::new().inner_margin(Margin::symmetric(26, 22)))
        .show(ctx, |ui| {
            ui.label(RichText::new("Profile").size(26.0).strong().color(pal.text));
            ui.add_space(10.0);
            if snap.overviews.is_empty() {
                ui.label(
                    RichText::new("No shared overview files in starter vault.")
                        .size(12.0)
                        .color(pal.text_muted),
                );
            } else {
                for name in &snap.overviews {
                    let active = state.selected.as_deref() == Some(name.as_str());
                    let btn = ui.add_sized(
                        [ui.available_width(), 34.0],
                        egui::Button::new(
                            RichText::new(name.trim_end_matches(".md"))
                                .size(12.5)
                                .color(if active {
                                    pal.accent
                                } else {
                                    pal.text_secondary
                                }),
                        ),
                    );
                    if btn.clicked() {
                        state.selected = Some(name.clone());
                        state.status = None;
                        if let Ok(note) = vault.read_memory(name) {
                            state.buffer = note.markdown;
                        }
                    }
                }
            }
        });

    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::symmetric(28, 22)))
        .show(ctx, |ui| {
            if let Some(ref name) = state.selected.clone() {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new(name).size(20.0).strong().color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(
                                RichText::new("Save file")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent),
                            ))
                            .clicked()
                        {
                            match vault.save_raw_overview(name, &state.buffer) {
                                Ok(()) => state.status = Some("Saved.".into()),
                                Err(e) => state.status = Some(format!("Error: {e}")),
                            }
                        }
                        if let Some(ref msg) = state.status {
                            ui.label(RichText::new(msg).size(12.0).color(pal.accent));
                        }
                    });
                });
                ui.add_space(12.0);
                ScrollArea::vertical().show(ui, |ui| {
                    ui.add_sized(
                        [
                            ui.available_width(),
                            (ui.available_height() - 12.0).max(260.0),
                        ],
                        TextEdit::multiline(&mut state.buffer)
                            .frame(false)
                            .code_editor()
                            .margin(Margin::same(12)),
                    );
                });
            } else {
                ui.label(
                    RichText::new(
                        "Open a shared AI Memory vault to view Profile & Overview documents.",
                    )
                    .size(14.0)
                    .color(pal.text_muted),
                );
            }
        });
}
