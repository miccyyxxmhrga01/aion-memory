use std::collections::BTreeMap;

use aion_core::team::{self, TeamAction, TeamJob, TeamRequest};
use aion_core::{Kind, Summary, Vault, VaultSnapshot};
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::{self, ThemePalette};

#[derive(Default)]
pub struct ProjectsState {
    pub selected_project: String,
    pub jobs: Vec<TeamJob>,
    pub new_run_open: bool,
    pub run_project: String,
    pub run_objective: String,
    pub run_calls: u32,
    pub run_repairs: u32,
    pub dirty: bool,
}

impl ProjectsState {
    pub fn ensure_loaded(&mut self) {
        if self.dirty || self.run_calls == 0 {
            self.jobs = team::list_jobs();
            if self.run_calls == 0 {
                self.run_calls = 12;
                self.run_repairs = 1;
            }
            self.dirty = false;
        }
    }

    pub fn invalidate(&mut self) {
        self.dirty = true;
    }
}

pub enum ProjectsAction {
    OpenNote(String),
    ReviewContext(String),
    AddProjectNote(String),
    Toast(String, bool),
}

fn project_name(note: &Summary) -> Option<&str> {
    if let Some(name) = note.project.as_deref() {
        return Some(name.trim()).filter(|name| !name.is_empty());
    }
    let mut names = note
        .metadata
        .tags
        .iter()
        .filter_map(|t| t.strip_prefix("project/"))
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let first = names.next()?;
    names.next().is_none().then_some(first)
}

fn group_notes<'a>(summaries: &'a [Summary]) -> BTreeMap<String, Vec<&'a Summary>> {
    let mut groups: BTreeMap<String, Vec<&'a Summary>> = BTreeMap::new();
    for note in summaries {
        let mut keys = Vec::new();
        if let Some(project) = project_name(note) {
            keys.push(project.to_string());
        } else if matches!(note.metadata.kind, Kind::Entity | Kind::Episodic) {
            for tag in &note.metadata.tags {
                if !matches!(tag.as_str(), "active" | "session" | "handoff") {
                    keys.push(tag.clone());
                }
            }
            if note.metadata.kind == Kind::Entity && keys.is_empty() {
                keys.push(note.display_title.clone());
            }
        }
        for k in keys {
            groups.entry(k).or_default().push(note);
        }
    }
    groups
}

pub fn show_projects(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    snap: &VaultSnapshot,
    state: &mut ProjectsState,
) -> Option<ProjectsAction> {
    state.ensure_loaded();
    let mut action = None;
    let groups = group_notes(&snap.summaries);
    let names: Vec<String> = groups.keys().cloned().collect();
    if !groups.contains_key(&state.selected_project) {
        state.selected_project = names.first().cloned().unwrap_or_default();
    }

    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::symmetric(30, 22)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(
                        RichText::new("Projects")
                            .size(26.0)
                            .strong()
                            .color(pal.text),
                    );
                    ui.label(
                        RichText::new(
                            "Background agent runs, notes, and session handoffs by project.",
                        )
                        .size(13.0)
                        .color(pal.text_secondary),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    if ui
                        .add(egui::Button::new(
                            RichText::new("+ Add project note")
                                .size(12.5)
                                .strong()
                                .color(pal.accent),
                        ))
                        .clicked()
                    {
                        action = Some(ProjectsAction::AddProjectNote(
                            state.selected_project.clone(),
                        ));
                    }
                    if ui
                        .add(egui::Button::new(
                            RichText::new(if state.new_run_open {
                                "Cancel run"
                            } else {
                                "+ New run"
                            })
                            .size(12.5)
                            .color(pal.accent),
                        ))
                        .clicked()
                    {
                        state.new_run_open = !state.new_run_open;
                    }
                    if ui.button("Refresh").clicked() {
                        state.dirty = true;
                    }
                });
            });

            // Optional New Agent Run form
            if state.new_run_open {
                ui.add_space(10.0);
                Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut state.run_project)
                                .frame(false)
                                .hint_text("Folder name (e.g. ExpenseSplitter)")
                                .desired_width(240.0),
                        );
                        ui.label(RichText::new("Max calls:").size(12.0).color(pal.text_muted));
                        ui.add(egui::DragValue::new(&mut state.run_calls).range(5..=40));
                        ui.label(RichText::new("Repairs:").size(12.0).color(pal.text_muted));
                        ui.add(egui::DragValue::new(&mut state.run_repairs).range(0..=5));
                    });
                    ui.add_space(6.0);
                    ui.add_sized(
                        [ui.available_width(), 54.0],
                        TextEdit::multiline(&mut state.run_objective)
                            .frame(false)
                            .hint_text("Describe the goal and acceptance criteria…"),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new(
                                RichText::new("Enqueue run")
                                    .size(12.5)
                                    .strong()
                                    .color(pal.accent),
                            ))
                            .clicked()
                        {
                            let req = TeamRequest {
                                project: state.run_project.trim().to_string(),
                                objective: state.run_objective.trim().to_string(),
                                inputs: Vec::new(),
                                max_calls: state.run_calls,
                                max_repairs: state.run_repairs,
                                budget_cents: None,
                                reserve_cents: None,
                            };
                            match team::start_job(req, vault.root()) {
                                Ok(job) => {
                                    state.new_run_open = false;
                                    state.run_project.clear();
                                    state.run_objective.clear();
                                    state.dirty = true;
                                    action = Some(ProjectsAction::Toast(
                                        format!(
                                            "Queued agent run {} ({})",
                                            job.spec.project, job.id
                                        ),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    action = Some(ProjectsAction::Toast(e.to_string(), true));
                                }
                            }
                        }
                    });
                });
            }

            // Background Team Runs strip
            if !state.jobs.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!("Background Agent Runs ({})", state.jobs.len()))
                        .size(13.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("team_runs_scroll")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for job in &state.jobs {
                            let state_col = match job.state.as_str() {
                                "completed" => theme::CORE_COLOR,
                                "failed" | "stopped" => theme::DANGER,
                                "paused" => theme::AMBER,
                                _ => pal.accent,
                            };
                            Frame::new()
                                .inner_margin(Margin::symmetric(14, 9))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&job.spec.project)
                                                .size(13.5)
                                                .strong()
                                                .color(pal.text),
                                        );
                                        ui.label(
                                            RichText::new(format!("[{}]", job.state))
                                                .size(11.5)
                                                .color(state_col),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "calls {}/{}  ·  repairs {}/{}",
                                                job.calls,
                                                job.spec.max_calls,
                                                job.repairs,
                                                job.spec.max_repairs
                                            ))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui.small_button("Stop").clicked() {
                                                    let _ = team::control_job(
                                                        &job.id,
                                                        TeamAction::Stop,
                                                    );
                                                    state.dirty = true;
                                                }
                                                if job.state == "paused" {
                                                    if ui.small_button("Resume").clicked() {
                                                        let _ = team::control_job(
                                                            &job.id,
                                                            TeamAction::Resume,
                                                        );
                                                        state.dirty = true;
                                                    }
                                                } else if ui.small_button("Pause").clicked() {
                                                    let _ = team::control_job(
                                                        &job.id,
                                                        TeamAction::Pause,
                                                    );
                                                    state.dirty = true;
                                                }
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&job.message)
                                            .size(12.0)
                                            .color(pal.text_secondary),
                                    );
                                });
                        }
                    });
            }

            ui.add_space(14.0);
            ui.add_space(10.0);

            if names.is_empty() {
                ui.label(
                    RichText::new("Add a project name to a note to see it here.")
                        .size(13.5)
                        .color(pal.text_muted),
                );
                return;
            }

            ui.horizontal_top(|ui| {
                // Left project list
                ui.allocate_ui_with_layout(
                    egui::vec2(220.0, ui.available_height()),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("proj_sidebar")
                            .show(ui, |ui| {
                                for name in &names {
                                    let count = groups.get(name).map(|v| v.len()).unwrap_or(0);
                                    let active = *name == state.selected_project;
                                    if ui
                                        .add_sized(
                                            [208.0, 32.0],
                                            egui::Button::new(
                                                RichText::new(format!("{name}  ({count})"))
                                                    .size(12.5)
                                                    .color(if active {
                                                        pal.accent
                                                    } else {
                                                        pal.text_secondary
                                                    }),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        state.selected_project = name.clone();
                                    }
                                }
                            });
                    },
                );

                ui.add_space(14.0);

                // Right note list
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.available_height()),
                    Layout::top_down(Align::Min),
                    |ui| {
                        // Legacy topic groups are useful to browse, but only an explicit
                        // project or project/<name> tag can start a scoped handoff.
                        if groups[&state.selected_project]
                            .iter()
                            .any(|note| project_name(note) == Some(state.selected_project.as_str()))
                        {
                            if ui
                                .button(RichText::new("Review in Lens").color(pal.accent))
                                .on_hover_text("Review this project's memories before copying")
                                .clicked()
                            {
                                action = Some(ProjectsAction::ReviewContext(
                                    state.selected_project.clone(),
                                ));
                            }
                            ui.add_space(6.0);
                        }
                        ScrollArea::vertical().id_salt("proj_notes").show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            if let Some(items) = groups.get(&state.selected_project) {
                                for item in items {
                                    Frame::new().inner_margin(Margin::symmetric(14, 10)).show(
                                        ui,
                                        |ui| {
                                            ui.horizontal(|ui| {
                                                let (dot, _) = ui.allocate_exact_size(
                                                    egui::vec2(8.0, 8.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    dot.center(),
                                                    3.5,
                                                    theme::kind_color(item.metadata.kind),
                                                );
                                                if ui
                                                    .link(
                                                        RichText::new(&item.display_title)
                                                            .size(13.5)
                                                            .strong()
                                                            .color(pal.text),
                                                    )
                                                    .clicked()
                                                {
                                                    action = Some(ProjectsAction::OpenNote(
                                                        item.path.clone(),
                                                    ));
                                                }
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(
                                                                item.metadata.updated.to_string(),
                                                            )
                                                            .size(11.5)
                                                            .color(pal.text_muted),
                                                        );
                                                    },
                                                );
                                            });
                                        },
                                    );
                                }
                            }
                        });
                    },
                );
            });
        });

    action
}
