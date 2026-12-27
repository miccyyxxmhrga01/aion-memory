use aion_core::{Kind, VaultSnapshot};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::{self, ThemePalette};

#[derive(Default)]
pub struct MemoriesFilter {
    pub query: String,
    pub kind: Option<Kind>,
    pub assistant: Option<String>,
    pub tag: String,
}

pub enum MemoriesAction {
    OpenNote(String),
    ShowOnMap(String),
}

pub fn show_memories(
    ctx: &egui::Context,
    pal: &ThemePalette,
    snap: &VaultSnapshot,
    filter: &mut MemoriesFilter,
) -> Option<MemoriesAction> {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::symmetric(32, 24)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(
                    RichText::new("Memories")
                        .size(26.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} total", snap.counts.total))
                        .size(13.0)
                        .color(pal.text_muted),
                );
            });
            ui.add_space(12.0);

            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut filter.query)
                        .frame(false)
                        .hint_text("Filter by title, tag, or project…")
                        .desired_width(280.0)
                        .margin(Margin::symmetric(10, 7)),
                );
                ui.add(
                    TextEdit::singleline(&mut filter.tag)
                        .frame(false)
                        .hint_text("Tag")
                        .desired_width(110.0)
                        .margin(Margin::symmetric(10, 7)),
                );

                for (label, k) in [
                    ("All", None),
                    ("Core", Some(Kind::Core)),
                    ("Sessions", Some(Kind::Episodic)),
                    ("Entities", Some(Kind::Entity)),
                ] {
                    let selected = filter.kind == k;
                    if ui
                        .add(egui::Button::new(RichText::new(label).size(12.5).color(
                            if selected {
                                pal.accent
                            } else {
                                pal.text_secondary
                            },
                        )))
                        .clicked()
                    {
                        filter.kind = k;
                    }
                }

                if let Some(ref a) = filter.assistant.clone() {
                    if ui
                        .add(egui::Button::new(
                            RichText::new(format!("Assistant: {a}  ×"))
                                .size(12.0)
                                .color(theme::AMBER),
                        ))
                        .clicked()
                    {
                        filter.assistant = None;
                    }
                }
            });

            ui.add_space(14.0);
            let q = filter.query.trim().to_lowercase();
            let wanted_tag = filter.tag.trim().trim_start_matches('#').to_lowercase();

            let items: Vec<_> = snap
                .summaries
                .iter()
                .filter(|s| {
                    if let Some(k) = filter.kind {
                        if s.metadata.kind != k {
                            return false;
                        }
                    }
                    if let Some(ref a) = filter.assistant {
                        if s.assistant.as_deref() != Some(a.as_str()) {
                            return false;
                        }
                    }
                    if !wanted_tag.is_empty()
                        && !s.metadata.tags.iter().any(|t| t.contains(&wanted_tag))
                    {
                        return false;
                    }
                    if !q.is_empty() {
                        let hit = s.display_title.to_lowercase().contains(&q)
                            || s.path.to_lowercase().contains(&q)
                            || s.project
                                .as_deref()
                                .unwrap_or("")
                                .to_lowercase()
                                .contains(&q)
                            || s.metadata.tags.iter().any(|t| t.contains(&q));
                        if !hit {
                            return false;
                        }
                    }
                    true
                })
                .collect();

            ui.label(
                RichText::new(format!("Showing {} notes", items.len()))
                    .size(12.0)
                    .color(pal.text_muted),
            );
            ui.add_space(8.0);

            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for item in items {
                    Frame::new()
                        .inner_margin(Margin::symmetric(0, 9))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let dot_col = theme::kind_color(item.metadata.kind);
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(8.0, 8.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(dot.center(), 3.5, dot_col);

                                let title_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.display_title)
                                            .size(14.0)
                                            .strong()
                                            .color(pal.text),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if title_resp.clicked() {
                                    action = Some(MemoriesAction::OpenNote(item.path.clone()));
                                }
                                if title_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 14.0;
                                        if ui
                                            .add(egui::Button::new(
                                                RichText::new("Map").size(11.5).color(pal.accent),
                                            ))
                                            .clicked()
                                        {
                                            action =
                                                Some(MemoriesAction::ShowOnMap(item.path.clone()));
                                        }
                                        if ui
                                            .add(egui::Button::new(
                                                RichText::new("Open").size(11.5).color(pal.text),
                                            ))
                                            .clicked()
                                        {
                                            action =
                                                Some(MemoriesAction::OpenNote(item.path.clone()));
                                        }
                                        ui.label(
                                            RichText::new(item.metadata.updated.to_string())
                                                .size(11.5)
                                                .color(pal.text_muted),
                                        );
                                        if let Some(ref a) = item.assistant {
                                            ui.label(
                                                RichText::new(a)
                                                    .size(11.5)
                                                    .color(pal.text_secondary),
                                            );
                                        }
                                    },
                                );
                            });
                            if item.project.is_some() || !item.metadata.tags.is_empty() {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    if let Some(ref p) = item.project {
                                        ui.label(
                                            RichText::new(format!("project: {p}"))
                                                .size(11.0)
                                                .color(theme::AMBER),
                                        );
                                    }
                                    for t in item.metadata.tags.iter().take(6) {
                                        ui.label(
                                            RichText::new(format!("#{t}"))
                                                .size(11.0)
                                                .color(pal.text_muted),
                                        );
                                    }
                                });
                            }
                        });
                }
            });
        });
    action
}
