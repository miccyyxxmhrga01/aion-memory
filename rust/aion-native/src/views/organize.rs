use std::collections::BTreeMap;

use aion_core::automatic::{self, Candidate, Category};
use aion_core::sources::{self, EvidenceCandidate};
use aion_core::{
    compute_insights, sync_project_files, MemoryInsights, SyncReport, Vault, VaultSnapshot,
};
use eframe::egui::{
    self, Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, TextEdit,
};

use crate::theme::{self, TagRule, ThemePalette};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrganizeTab {
    #[default]
    Projects,
    Topics,
    Folders,
    Ideas,
    Evidence,
    Rules,
}

#[derive(Default)]
pub struct OrganizeState {
    pub insights: Option<MemoryInsights>,
    pub evidence: Vec<EvidenceCandidate>,
    pub tab: OrganizeTab,
    pub dirty: bool,
    pub new_rule_field: String,
    pub new_rule_pattern: String,
    pub new_rule_tag: String,
}

impl OrganizeState {
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    fn ensure_loaded(&mut self, vault: &Vault) {
        if self.insights.is_none() || self.dirty {
            self.insights = Some(compute_insights(vault, None, None));
            self.evidence = sources::extract_evidence(vault, 30);
            if self.new_rule_field.is_empty() {
                self.new_rule_field = "contains".into();
            }
            self.dirty = false;
        }
    }
}

pub enum OrganizeAction {
    OpenNote(String),
    HighlightPaths(Vec<String>),
    Synced(SyncReport),
    Toast(String, bool),
    RulesChanged,
}

pub fn show_organize(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    snap: &VaultSnapshot,
    rules: &mut Vec<TagRule>,
    state: &mut OrganizeState,
) -> Option<OrganizeAction> {
    state.ensure_loaded(vault);
    let mut action = None;

    egui::CentralPanel::default()
        .frame(
            Frame::new().inner_margin(Margin::symmetric(32, 22)),
        )
        .show(ctx, |ui| {
            let Some(ref ins) = state.insights else {
                return;
            };

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(RichText::new("Organize").size(26.0).strong().color(pal.text));
                    ui.label(
                        RichText::new(format!(
                            "{} projects  ·  {} topics  ·  {} tags  ·  {} evidence excerpts",
                            ins.projects.len(),
                            ins.topics.len(),
                            ins.tags.len(),
                            state.evidence.len()
                        ))
                        .size(12.5)
                        .color(pal.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Sync Aion Projects/")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent),
                            ),
                        )
                        .clicked()
                    {
                        match sync_project_files(vault) {
                            Ok(report) => action = Some(OrganizeAction::Synced(report)),
                            Err(e) => action = Some(OrganizeAction::Toast(e.to_string(), true)),
                        }
                    }
                    if ui.button("Refresh").clicked() {
                        state.dirty = true;
                    }
                });
            });

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in [
                    (OrganizeTab::Projects, format!("Project docs ({})", ins.projects.len())),
                    (OrganizeTab::Topics, format!("Topic hubs ({})", ins.topics.len())),
                    (OrganizeTab::Folders, "Folders".into()),
                    (OrganizeTab::Ideas, "Ideas & beliefs".into()),
                    (OrganizeTab::Evidence, format!("Evidence ({})", state.evidence.len())),
                    (OrganizeTab::Rules, format!("Rules ({})", rules.len())),
                ] {
                    let sel = state.tab == tab;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(12.0).color(if sel {
                                pal.accent
                            } else {
                                pal.text_secondary
                            })),
                        )
                        .clicked()
                    {
                        state.tab = tab;
                    }
                }
            });

            ui.add_space(14.0);
            match state.tab {
                OrganizeTab::Projects => {
                    if ins.projects.is_empty() {
                        ui.label(
                            RichText::new("Add a `project` property or `project/<name>` tag to create a project doc.")
                                .color(pal.text_muted),
                        );
                    } else {
                        ScrollArea::vertical().id_salt("org_proj").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            for p in &ins.projects {
                                Frame::new().inner_margin(Margin::symmetric(16, 13))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&p.name).size(16.0).strong().color(pal.text));
                                            ui.label(
                                                RichText::new(format!("{} notes · {}", p.count, p.latest_date))
                                                    .size(12.0)
                                                    .color(theme::AMBER),
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui.small_button("Highlight on map").clicked() {
                                                    action = Some(OrganizeAction::HighlightPaths(p.paths.clone()));
                                                }
                                                if ui.small_button("Copy Markdown").clicked() {
                                                    let mut md = format!("# {}\n", p.name);
                                                    for c in p.latest_handoff.iter().chain(p.decisions.iter()) {
                                                        md.push_str(&format!("\n- {} — [[{}]] · line {}", c.text, c.path.trim_end_matches(".md"), c.line));
                                                    }
                                                    ctx.copy_text(md);
                                                    action = Some(OrganizeAction::Toast(format!("Copied {} doc.", p.name), false));
                                                }
                                            });
                                        });
                                        for c in p.latest_handoff.iter().chain(p.decisions.iter().take(4)) {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(format!("• {}", c.text)).size(12.5).color(pal.text_secondary));
                                                if ui.link(RichText::new(format!("{}:{}", c.title, c.line)).size(11.0).color(pal.text_muted)).clicked() {
                                                    action = Some(OrganizeAction::OpenNote(c.path.clone()));
                                                }
                                            });
                                        }
                                    });
                            }
                        });
                    }
                }
                OrganizeTab::Topics => {
                    ScrollArea::vertical().id_salt("org_topics").show(ui, |ui| {
                        ui.label(RichText::new("Recurring Topics (click to highlight on 3D map)").strong().color(pal.text));
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                            for t in &ins.topics {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(format!("{} · {}", t.topic, t.count)).size(12.0).color(pal.accent)),
                                    )
                                    .clicked()
                                {
                                    action = Some(OrganizeAction::HighlightPaths(t.paths.clone()));
                                }
                            }
                        });
                        ui.add_space(18.0);
                        ui.label(RichText::new("Tags").strong().color(pal.text));
                        ui.add_space(6.0);
                        let max_tag = ins.tags.first().map(|(_, c)| *c).unwrap_or(1).max(1) as f32;
                        for (tag, count) in ins.tags.iter().take(24) {
                            ui.horizontal(|ui| {
                                ui.add_sized([180.0, 18.0], egui::Label::new(RichText::new(format!("#{tag}")).size(12.5).color(pal.text_secondary)).truncate());
                                let bar_w = (ui.available_width() - 60.0).clamp(80.0, 320.0);
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 6.0), egui::Sense::hover());
                                ui.painter().rect_filled(rect, CornerRadius::same(3), pal.surface_hover);
                                let fw = (bar_w * (*count as f32 / max_tag)).max(4.0);
                                ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(fw, 6.0)), CornerRadius::same(3), pal.accent);
                                ui.label(RichText::new(count.to_string()).strong().color(pal.text));
                            });
                        }
                    });
                }
                OrganizeTab::Folders => {
                    let mut folders: BTreeMap<String, Vec<&aion_core::Summary>> = BTreeMap::new();
                    for s in &snap.summaries {
                        let key = s
                            .project
                            .clone()
                            .unwrap_or_else(|| s.metadata.kind.label().to_string());
                        folders.entry(key).or_default().push(s);
                    }
                    ScrollArea::vertical().id_salt("org_folders").show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        for (name, items) in folders {
                            Frame::new().inner_margin(Margin::symmetric(14, 11))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(format!("📁 {name} ({})", items.len())).strong().color(pal.text));
                                    for item in items.iter().take(6) {
                                        if ui.link(RichText::new(&item.display_title).size(12.5).color(pal.text_secondary)).clicked() {
                                            action = Some(OrganizeAction::OpenNote(item.path.clone()));
                                        }
                                    }
                                });
                        }
                    });
                }
                OrganizeTab::Ideas => {
                    let ideas: Vec<_> = snap
                        .summaries
                        .iter()
                        .filter(|s| {
                            s.metadata.tags.iter().any(|t| t == "idea" || t == "belief")
                                || s.display_title.to_lowercase().contains("idea")
                                || s.display_title.to_lowercase().contains("belief")
                        })
                        .collect();
                    if ideas.is_empty() {
                        ui.label(
                            RichText::new("Tag notes with #idea or #belief to collect them here.")
                                .color(pal.text_muted),
                        );
                    } else {
                        ScrollArea::vertical().id_salt("org_ideas").show(ui, |ui| {
                            for s in ideas {
                                if ui.link(RichText::new(&s.display_title).size(14.0).color(pal.text)).clicked() {
                                    action = Some(OrganizeAction::OpenNote(s.path.clone()));
                                }
                            }
                        });
                    }
                }
                OrganizeTab::Evidence => {
                    if state.evidence.is_empty() {
                        ui.label(
                            RichText::new("No factual excerpts found in archived Sources yet. Import a chat or document in Sources first.")
                                .color(pal.text_muted),
                        );
                    } else {
                        ScrollArea::vertical().id_salt("org_evidence").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            for ev in &state.evidence {
                                Frame::new().inner_margin(Margin::symmetric(14, 10))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(format!("{} · {} (line {})", ev.title, ev.source, ev.line)).size(11.5).color(pal.accent));
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui.small_button("Approve to Shared memory").clicked() {
                                                    let title: String = ev.title.chars().take(48).collect();
                                                    let cand = Candidate {
                                                        title,
                                                        fact: ev.text.clone(),
                                                        category: Category::Decision,
                                                        project: None,
                                                        links: vec![],
                                                        previous_fact: None,
                                                        decision: None,
                                                        next_step: None,
                                                        open_questions: None,
                                                        outputs: None,
                                                    };
                                                    match automatic::capture(vault, &cand, Some("Import")) {
                                                        Ok(res) => action = Some(OrganizeAction::Toast(format!("Evidence result: {:?}", res.status), false)),
                                                        Err(e) => action = Some(OrganizeAction::Toast(e.to_string(), true)),
                                                    }
                                                }
                                            });
                                        });
                                        ui.label(RichText::new(&ev.text).size(12.5).color(pal.text_secondary));
                                    });
                            }
                        });
                    }
                }
                OrganizeTab::Rules => {
                    ui.label(
                        RichText::new("Local auto-tagging rules saved in %LOCALAPPDATA%\\Aion\\native-prefs.json.")
                            .size(12.5)
                            .color(pal.text_secondary),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        for f in ["contains", "project", "tag"] {
                            if crate::theme::choice(ui, state.new_rule_field == f, f).clicked() {
                                state.new_rule_field = f.into();
                            }
                        }
                        ui.add(TextEdit::singleline(&mut state.new_rule_pattern).frame(false).hint_text("Match text").desired_width(140.0));
                        ui.add(TextEdit::singleline(&mut state.new_rule_tag).frame(false).hint_text("Add tag").desired_width(120.0));
                        if ui.button("Add rule").clicked() {
                            if !state.new_rule_pattern.trim().is_empty() && !state.new_rule_tag.trim().is_empty() {
                                rules.push(TagRule {
                                    field: state.new_rule_field.clone(),
                                    pattern: state.new_rule_pattern.trim().to_string(),
                                    add_tag: state.new_rule_tag.trim().trim_start_matches('#').to_lowercase(),
                                });
                                state.new_rule_pattern.clear();
                                state.new_rule_tag.clear();
                                action = Some(OrganizeAction::RulesChanged);
                            }
                        }
                    });
                    ui.add_space(10.0);
                    let mut remove_idx = None;
                    for (i, r) in rules.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("If {} contains \"{}\" → #{}", r.field, r.pattern, r.add_tag)).color(pal.text_secondary));
                            if ui.small_button("Remove").clicked() {
                                remove_idx = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_idx {
                        rules.remove(i);
                        action = Some(OrganizeAction::RulesChanged);
                    }
                }
            }
        });

    action
}
