use std::collections::{BTreeMap, BTreeSet};

use aion_core::{AskOrder, AskSourceHit, Kind, Vault, VaultSnapshot};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, TextEdit,
};

use crate::theme::{self, ThemePalette};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExploreTab {
    #[default]
    Ask,
    Timeline,
    Waves,
    Charts,
}

#[derive(Default)]
pub struct ExploreState {
    pub tab: ExploreTab,
    pub query: String,
    pub project: String,
    pub tag: String,
    pub force_first: bool,
    pub include_archive: bool,
    pub results: Vec<AskSourceHit>,
    pub mode: Option<&'static str>,
    pub order: Option<AskOrder>,
    pub searched: bool,
    pub error: Option<String>,
    pub smooth_waves: bool,
    pub chart_row: ChartAxis,
    pub chart_col: ChartAxis,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartAxis {
    #[default]
    Project,
    Kind,
    Assistant,
    Month,
    Tag,
}

impl ChartAxis {
    const ALL: [Self; 5] = [
        Self::Project,
        Self::Kind,
        Self::Assistant,
        Self::Month,
        Self::Tag,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Project => "Project",
            Self::Kind => "Type",
            Self::Assistant => "Assistant",
            Self::Month => "Month",
            Self::Tag => "Tag",
        }
    }
}

pub enum ExploreAction {
    OpenNote(String),
    OpenSource(String),
    ShowOnMap(String),
}

const WAVE_COLORS: [Color32; 5] = [
    Color32::from_rgb(103, 238, 245),
    Color32::from_rgb(174, 154, 255),
    Color32::from_rgb(242, 179, 110),
    Color32::from_rgb(238, 145, 189),
    Color32::from_rgb(140, 223, 179),
];

pub fn show_explore(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    snap: &VaultSnapshot,
    state: &mut ExploreState,
) -> Option<ExploreAction> {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(
            Frame::new().inner_margin(Margin::symmetric(32, 22)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(RichText::new("Ask Aion").size(26.0).strong().color(pal.text));
                ui.add_space(16.0);
                for (tab, label) in [
                    (ExploreTab::Ask, "Question"),
                    (ExploreTab::Timeline, "Timeline"),
                    (ExploreTab::Waves, "Topic waves"),
                    (ExploreTab::Charts, "Charts"),
                ] {
                    let sel = state.tab == tab;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(12.5).color(if sel {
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
            ui.add_space(12.0);

            match state.tab {
                ExploreTab::Ask => {
                    ui.label(
                        RichText::new(
                            "Search your memories by meaning or keyword. Each result links to the original passage.",
                        )
                        .size(12.5)
                        .color(pal.text_secondary),
                    );
                    ui.add_space(8.0);
                    let mut run = false;
                    ui.horizontal_wrapped(|ui| {
                        let q_resp = ui.add(
                            TextEdit::singleline(&mut state.query).frame(false)
                                .hint_text("What did we decide about startup?")
                                .desired_width((ui.available_width() - 396.0).max(200.0))
                                .margin(Margin::symmetric(12, 9)),
                        );
                        if q_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            run = true;
                        }
                        ui.add(
                            TextEdit::singleline(&mut state.project).frame(false)
                                .hint_text("Project")
                                .desired_width(112.0)
                                .margin(Margin::symmetric(10, 9)),
                        );
                        ui.add(
                            TextEdit::singleline(&mut state.tag).frame(false)
                                .hint_text("Tag")
                                .desired_width(88.0)
                                .margin(Margin::symmetric(10, 9)),
                        );
                        if ui
                            .add_sized(
                                [82.0, 36.0],
                                egui::Button::new(
                                    RichText::new("Ask")
                                        .size(13.0)
                                        .strong()
                                        .color(pal.accent),
                                ),
                            )
                            .clicked()
                        {
                            run = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut state.force_first, "Earliest mention first");
                        ui.add_space(10.0);
                        ui.checkbox(&mut state.include_archive, "Include archived sources");
                    });

                    if run {
                        state.searched = true;
                        state.error = None;
                        let proj = if state.project.trim().is_empty() {
                            None
                        } else {
                            Some(state.project.trim())
                        };
                        let tag = if state.tag.trim().is_empty() {
                            None
                        } else {
                            Some(state.tag.trim())
                        };
                        match vault.ask_aion_hybrid(
                            &state.query,
                            proj,
                            tag,
                            20,
                            state.include_archive,
                            state.force_first,
                        ) {
                            Ok(resp) => {
                                state.mode = Some(resp.mode);
                                state.order = Some(resp.order);
                                state.results = resp.sources;
                            }
                            Err(e) => {
                                state.results.clear();
                                state.mode = None;
                                state.order = None;
                                state.error = Some(e.to_string());
                            }
                        }
                    }

                    if let Some(ref err) = state.error {
                        ui.label(RichText::new(err).color(theme::DANGER));
                    }
                    if let (Some(mode), Some(order)) = (state.mode, state.order) {
                        if !state.results.is_empty() {
                            let ord = if order == AskOrder::First {
                                "earliest first"
                            } else {
                                "relevance"
                            };
                            ui.label(
                                RichText::new(format!(
                                    "Mode: {mode}  ·  {ord}  ·  {} sources",
                                    state.results.len()
                                ))
                                .size(11.5)
                                .color(pal.accent),
                            );
                        }
                    }
                    ui.add_space(8.0);
                    if state.searched && state.results.is_empty() && state.error.is_none() {
                        ui.label(
                            RichText::new("No matching passages found.")
                                .color(pal.text_muted),
                        );
                    }

                    ScrollArea::vertical().id_salt("ask_hits").show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        for hit in &state.results {
                            Frame::new().inner_margin(Margin::symmetric(16, 12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&hit.title)
                                                .size(14.5)
                                                .strong()
                                                .color(pal.text),
                                        );
                                        if let Some(k) = hit.kind {
                                            ui.label(
                                                RichText::new(k.label())
                                                    .size(11.0)
                                                    .color(theme::kind_color(k)),
                                            );
                                        }
                                        if let Some(ref p) = hit.project {
                                            ui.label(
                                                RichText::new(format!("· {p}"))
                                                    .size(11.5)
                                                    .color(theme::AMBER),
                                            );
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Show on map")
                                                            .size(12.0)
                                                            .color(pal.accent),
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                action =
                                                    Some(ExploreAction::ShowOnMap(hit.path.clone()));
                                            }
                                            let open_lbl = if hit.is_archive {
                                                "Open source"
                                            } else {
                                                "Open note"
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(open_lbl)
                                                            .size(12.0)
                                                            .color(pal.text),
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                if let Some(ref sid) = hit.source_id {
                                                    action = Some(ExploreAction::OpenSource(
                                                        sid.clone(),
                                                    ));
                                                } else {
                                                    action = Some(ExploreAction::OpenNote(
                                                        hit.path.clone(),
                                                    ));
                                                }
                                            }
                                        });
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(&hit.excerpt)
                                            .size(13.0)
                                            .color(pal.text_secondary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "{}:{}  ·  {}",
                                            hit.path, hit.line, hit.date
                                        ))
                                        .size(11.0)
                                        .monospace()
                                        .color(pal.text_muted),
                                    );
                                });
                        }
                    });
                }
                ExploreTab::Timeline => {
                    let mut items = snap.summaries.clone();
                    items.sort_by(|a, b| b.metadata.updated.cmp(&a.metadata.updated));
                    ScrollArea::vertical().id_salt("timeline_scroll").show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let mut last_date = String::new();
                        for s in &items {
                            let d = s.metadata.updated.to_string();
                            if d != last_date {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&d).size(12.5).strong().color(pal.accent),
                                );
                                last_date = d;
                            }
                            Frame::new().inner_margin(Margin::symmetric(14, 9))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if ui
                                            .link(
                                                RichText::new(&s.display_title)
                                                    .size(13.5)
                                                    .color(pal.text),
                                            )
                                            .clicked()
                                        {
                                            action = Some(ExploreAction::OpenNote(s.path.clone()));
                                        }
                                        ui.label(
                                            RichText::new(s.metadata.kind.label())
                                                .size(11.0)
                                                .color(theme::kind_color(s.metadata.kind)),
                                        );
                                        if let Some(ref p) = s.project {
                                            ui.label(
                                                RichText::new(p)
                                                    .size(11.0)
                                                    .color(theme::AMBER),
                                            );
                                        }
                                    });
                                });
                        }
                    });
                }
                ExploreTab::Waves => {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Project / type activity over months")
                                .size(13.0)
                                .color(pal.text_secondary),
                        );
                        ui.checkbox(&mut state.smooth_waves, "3-period average");
                    });
                    ui.add_space(10.0);
                    draw_topic_waves(ui, pal, snap, state.smooth_waves);
                }
                ExploreTab::Charts => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Rows:").size(12.0).color(pal.text_muted));
                        for axis in ChartAxis::ALL {
                            if crate::theme::choice(ui, state.chart_row == axis, axis.label())
                                .clicked()
                            {
                                state.chart_row = axis;
                            }
                        }
                        ui.add_space(14.0);
                        ui.label(RichText::new("Columns:").size(12.0).color(pal.text_muted));
                        for axis in [ChartAxis::Month, ChartAxis::Kind, ChartAxis::Assistant] {
                            if crate::theme::choice(ui, state.chart_col == axis, axis.label())
                                .clicked()
                            {
                                state.chart_col = axis;
                            }
                        }
                    });
                    ui.add_space(12.0);
                    draw_crosstab_chart(ui, pal, snap, state.chart_row, state.chart_col);
                }
            }
        });
    action
}

fn axis_values(s: &aion_core::Summary, axis: ChartAxis) -> Vec<String> {
    match axis {
        ChartAxis::Project => vec![s.project.clone().unwrap_or_else(|| "(Unassigned)".into())],
        ChartAxis::Kind => vec![match s.metadata.kind {
            Kind::Core => "Core".into(),
            Kind::Episodic => "Session".into(),
            Kind::Entity => "Entity".into(),
        }],
        ChartAxis::Assistant => vec![s.assistant.clone().unwrap_or_else(|| "Unknown".into())],
        ChartAxis::Month => vec![s.metadata.updated.format("%Y-%m").to_string()],
        ChartAxis::Tag => {
            if s.metadata.tags.is_empty() {
                vec!["(No tag)".into()]
            } else {
                s.metadata.tags.iter().take(2).cloned().collect()
            }
        }
    }
}

fn draw_topic_waves(ui: &mut egui::Ui, pal: &ThemePalette, snap: &VaultSnapshot, smooth: bool) {
    let mut months_set = BTreeSet::new();
    let mut series_map: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for s in &snap.summaries {
        let month = s.metadata.updated.format("%Y-%m").to_string();
        months_set.insert(month.clone());
        let label = s
            .project
            .clone()
            .unwrap_or_else(|| s.metadata.kind.label().to_string());
        *series_map
            .entry(label)
            .or_default()
            .entry(month)
            .or_insert(0) += 1;
    }
    let months: Vec<String> = months_set.into_iter().collect();
    if months.is_empty() {
        ui.label(RichText::new("No notes to plot yet.").color(pal.text_muted));
        return;
    }
    let mut totals: Vec<(String, usize)> = series_map
        .iter()
        .map(|(k, m)| (k.clone(), m.values().sum()))
        .collect();
    totals.sort_by(|a, b| b.1.cmp(&a.1));
    totals.truncate(5);

    // Legend
    ui.horizontal_wrapped(|ui| {
        for (i, (name, total)) in totals.iter().enumerate() {
            let col = WAVE_COLORS[i % WAVE_COLORS.len()];
            let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, col);
            ui.label(
                RichText::new(format!("{name} ({total})"))
                    .size(12.0)
                    .color(pal.text_secondary),
            );
            ui.add_space(10.0);
        }
    });
    ui.add_space(8.0);

    let plot_w = ui.available_width().max(260.0);
    let plot_h = 220.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(plot_w, plot_h), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let inner = rect.shrink2(egui::vec2(28.0, 24.0));
    let mut peak = 1.0_f32;
    for (name, _) in &totals {
        if let Some(map) = series_map.get(name) {
            for &v in map.values() {
                peak = peak.max(v as f32);
            }
        }
    }

    for (si, (name, _)) in totals.iter().enumerate() {
        let Some(map) = series_map.get(name) else {
            continue;
        };
        let raw: Vec<f32> = months
            .iter()
            .map(|m| *map.get(m).unwrap_or(&0) as f32)
            .collect();
        let vals: Vec<f32> = if smooth && raw.len() >= 3 {
            (0..raw.len())
                .map(|i| {
                    let lo = i.saturating_sub(1);
                    let hi = (i + 1).min(raw.len() - 1);
                    let slice = &raw[lo..=hi];
                    slice.iter().sum::<f32>() / slice.len() as f32
                })
                .collect()
        } else {
            raw
        };
        let col = WAVE_COLORS[si % WAVE_COLORS.len()];
        let pts: Vec<egui::Pos2> = vals
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = if vals.len() == 1 {
                    inner.center().x
                } else {
                    inner.left() + (i as f32 / (vals.len() - 1) as f32) * inner.width()
                };
                let y = inner.bottom() - (*v / peak) * inner.height();
                egui::pos2(x, y)
            })
            .collect();
        for w in pts.windows(2) {
            p.line_segment([w[0], w[1]], egui::Stroke::new(2.2_f32, col));
        }
        for pt in pts {
            p.circle_filled(pt, 3.2, col);
        }
    }

    // X-axis labels
    let step = (months.len() / 6).max(1);
    for (i, m) in months.iter().enumerate() {
        if i % step == 0 || i == months.len() - 1 {
            let x = if months.len() == 1 {
                inner.center().x
            } else {
                inner.left() + (i as f32 / (months.len() - 1) as f32) * inner.width()
            };
            p.text(
                egui::pos2(x, rect.bottom() - 8.0),
                egui::Align2::CENTER_BOTTOM,
                m,
                egui::FontId::proportional(10.5),
                pal.text_muted,
            );
        }
    }
}

fn draw_crosstab_chart(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &VaultSnapshot,
    row_axis: ChartAxis,
    col_axis: ChartAxis,
) {
    let mut cols_set = BTreeSet::new();
    let mut cells: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for s in &snap.summaries {
        for r in axis_values(s, row_axis) {
            for c in axis_values(s, col_axis) {
                cols_set.insert(c.clone());
                *cells.entry(r.clone()).or_default().entry(c).or_insert(0) += 1;
            }
        }
    }
    let cols: Vec<String> = cols_set.into_iter().collect();
    let mut rows: Vec<(String, usize)> = cells
        .iter()
        .map(|(r, m)| (r.clone(), m.values().sum()))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    let max_row = rows.first().map(|r| r.1).unwrap_or(1).max(1) as f32;

    ScrollArea::both()
        .id_salt("crosstab_scroll")
        .show(ui, |ui| {
            egui::Grid::new("crosstab_grid")
                .striped(false)
                .spacing([18.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new(row_axis.label()).strong().color(pal.accent));
                    ui.label(RichText::new("Total").strong().color(pal.accent));
                    for c in &cols {
                        ui.label(RichText::new(c).strong().color(pal.text_secondary));
                    }
                    ui.end_row();

                    for (r, total) in rows.iter().take(25) {
                        ui.label(RichText::new(r).color(pal.text));
                        ui.horizontal(|ui| {
                            let w = (*total as f32 / max_row * 68.0).max(4.0);
                            let (bar, _) =
                                ui.allocate_exact_size(egui::vec2(w, 6.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(bar, CornerRadius::same(3), pal.accent);
                            ui.label(RichText::new(total.to_string()).strong().color(pal.text));
                        });
                        let row_map = cells.get(r);
                        for c in &cols {
                            let v = row_map.and_then(|m| m.get(c)).copied().unwrap_or(0);
                            ui.label(
                                RichText::new(if v == 0 { "—".into() } else { v.to_string() })
                                    .color(if v == 0 {
                                        pal.text_muted
                                    } else {
                                        pal.text_secondary
                                    }),
                            );
                        }
                        ui.end_row();
                    }
                });
        });
}
