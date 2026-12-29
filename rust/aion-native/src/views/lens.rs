mod galaxy;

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
    Map(BTreeSet<String>),
    Changed,
    Copied,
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
    pub fn new(routes: crate::nerve_routes::Bundle) -> Self {
        let mut lens = Self::default();
        lens.scene.routes = Some(routes);
        lens
    }
    pub fn reset_vault(&mut self) {
        let routes = self.scene.routes.take();
        *self = Self::default();
        self.scene.routes = routes;
    }
    pub fn focus_search(&mut self) {
        self.focus_query = true;
        self.preview = None;
    }

    pub fn project(&mut self, name: String) {
        self.filter = Filter {
            scope: Scope::Project(name),
            ..Default::default()
        };
        self.selected = None;
        self.scene.reset();
        self.previous = None;
    }
    pub fn invalidate(&mut self) {
        self.index = None;
        self.previous = None;
        self.preview = None;
    }

    fn refresh(&mut self, snapshot: &VaultSnapshot, placed: &[PlacedNode]) {
        let index = self.index.as_ref().unwrap();
        if self.previous.as_ref() == Some(&self.filter) {
            return;
        }
        if let Scope::Project(p) = &self.filter.scope {
            let key = p.to_lowercase();
            if let Some(scope) = index
                .scopes
                .iter()
                .find(|scope| matches!(scope,Scope::Project(n) if n.to_lowercase()==key))
            {
                self.filter.scope = scope.clone();
            }
        }
        self.preview = None;
        self.cursor = None;
        self.ids = index.select(&self.filter);
        self.counts.clear();
        let mut all = self.filter.clone();
        all.domain = None;
        let matches = index.select(&all);
        self.total = matches.len();
        for i in matches {
            for d in &index.entries[i].domains {
                *self.counts.entry(d.clone()).or_insert(0) += 1;
            }
        }
        if !self
            .ids
            .iter()
            .any(|i| Some(&index.entries[*i].note.path) == self.selected.as_ref())
        {
            self.selected = None;
        }
        self.scene.rebuild(
            index,
            &self.ids,
            snapshot,
            placed,
            self.filter.domain.as_deref(),
        );
        self.previous = Some(self.filter.clone());
    }

    fn controls(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let ix = self.index.as_ref().unwrap();
        ui.heading(RichText::new("Context Lens").size(23.).color(pal.text));
        ui.add_space(13.);
        let old = self.filter.scope.clone();
        egui::ComboBox::from_id_salt("lens_scope")
            .width(190.)
            .truncate()
            .selected_text(scope_label(&self.filter.scope))
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.filter.scope,
                    Scope::Universe,
                    "All projects · browse",
                );
                for scope in &ix.scopes {
                    ui.selectable_value(&mut self.filter.scope, scope.clone(), scope_label(scope));
                }
            });
        if self.filter.scope != old {
            self.filter.query.clear();
            self.filter.omitted.clear();
            self.filter.domain = None;
            self.scene.reset();
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.filter.query)
                .desired_width(if ui.available_width() < 710. {
                    155.
                } else {
                    230.
                })
                .margin(Margin::symmetric(10, 6))
                .hint_text("Search this selection"),
        );
        if self.focus_query {
            search.request_focus();
            self.focus_query = false;
        }
        if ui
            .add_enabled(
                !self.filter.query.is_empty() || self.filter.domain.is_some(),
                egui::Button::new("Clear filters"),
            )
            .clicked()
        {
            self.filter.query.clear();
            self.filter.domain = None;
        }
    }

    fn actions(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        snapshot: &VaultSnapshot,
        placed: &[PlacedNode],
        wide: bool,
    ) {
        if !wide && self.preview.is_none() {
            egui::ComboBox::from_id_salt("compact_domains")
                .width(150.)
                .truncate()
                .selected_text(self.filter.domain.as_deref().unwrap_or("All domains"))
                .show_ui(ui, |ui| {
                    ui.set_min_width(180.);
                    self.legend(ui, pal);
                });
            self.refresh(snapshot, placed);
        }
        let can_export = self.filter.scope != Scope::Universe && !self.ids.is_empty();
        ui.add_space(6.);
        if self.preview.is_some() {
            if ui.button("Back to map").clicked() {
                self.preview = None;
            }
        } else if ui
            .add_enabled_ui(can_export, |ui| theme::primary(ui, "Review context"))
            .inner
            .on_disabled_hover_text("Choose a scope with at least one memory.")
            .clicked()
        {
            self.preview = self.index.as_ref().unwrap().preview(&self.filter);
        }
        if !self.filter.omitted.is_empty()
            && ui
                .button(format!("Restore {} omitted", self.filter.omitted.len()))
                .clicked()
        {
            self.filter.omitted.clear();
            self.refresh(snapshot, placed);
        }
    }

    fn legend(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        ui.spacing_mut().item_spacing.y = 6.;
        ScrollArea::vertical()
            .id_salt("domain_legend")
            .show(ui, |ui| {
                ui.add_space(3.);
                let mut row = |domain: Option<&str>, count: usize| {
                    let selected = self.filter.domain.as_deref() == domain;
                    let name = domain.unwrap_or("All domains");
                    let (bounds, response) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 4., 34.),
                        egui::Sense::click(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            selected,
                            format!("{name}, {}", memory_count(count)),
                        )
                    });
                    let v = ui.style().interact_selectable(&response, selected);
                    let paint = ui.painter();
                    paint.rect(
                        bounds,
                        6.,
                        v.weak_bg_fill,
                        if selected {
                            ui.visuals().selection.stroke
                        } else {
                            v.bg_stroke
                        },
                        egui::StrokeKind::Inside,
                    );
                    if let Some(d) = domain {
                        paint.circle_filled(
                            bounds.left_center() + vec2(15., 0.),
                            4.,
                            galaxy::color(d),
                        );
                    }
                    if selected {
                        paint.rect_filled(
                            egui::Rect::from_center_size(
                                bounds.left_center() + vec2(2., 0.),
                                vec2(3., 18.),
                            ),
                            1.,
                            pal.accent,
                        );
                    }
                    let right = paint.text(
                        bounds.right_center() - vec2(11., 0.),
                        egui::Align2::RIGHT_CENTER,
                        count,
                        egui::FontId::proportional(13.),
                        pal.text_secondary,
                    );
                    let start =
                        bounds.left_center() + vec2(if domain.is_some() { 28. } else { 13. }, 0.);
                    theme::clipped(
                        ui,
                        start,
                        right.left() - start.x - 5.,
                        name,
                        14.,
                        if selected { pal.accent } else { pal.text },
                    );
                    theme::focus_ring(ui, &response);
                    if response
                        .on_hover_text(format!("{name} · {}", memory_count(count)))
                        .clicked()
                    {
                        self.filter.domain = domain.filter(|_| !selected).map(str::to_owned);
                    }
                };
                row(None, self.total);
                for (d, n) in &self.counts {
                    row(Some(d), *n);
                }
            });
    }

    fn detail(&mut self, ui: &mut egui::Ui, pal: &ThemePalette, action: &mut Option<Action>) {
        let ix = self.index.as_ref().unwrap();
        let mut change = None;
        if let Some(path) = self.selected.clone() {
            if let Some(entry) = self
                .ids
                .iter()
                .map(|i| &ix.entries[*i])
                .find(|e| e.note.path == path)
            {
                if ui.button("‹  Back to results").clicked() {
                    self.selected = None;
                    return;
                }
                ui.add_space(5.);
                ScrollArea::vertical()
                    .id_salt(("detail", &path))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.;
                        ui.add(
                            egui::Label::new(
                                RichText::new(&entry.note.display_title)
                                    .size(21.)
                                    .color(pal.text),
                            )
                            .wrap(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {}",
                                scope_label(&entry.scope),
                                entry.domains.join(" · ")
                            ))
                            .size(14.)
                            .color(pal.accent),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}   ·   {}",
                                entry.note.assistant.as_deref().unwrap_or("Local"),
                                entry.note.metadata.updated
                            ))
                            .size(13.)
                            .color(pal.text_secondary),
                        );
                        if !entry.evidence.is_empty() {
                            ui.label(
                                RichText::new(&entry.evidence)
                                    .size(13.)
                                    .color(pal.text_secondary),
                            );
                        }
                        ui.add_space(5.);
                        ui.separator();
                        ui.add_space(5.);
                        let body = entry.excerpt();
                        for paragraph in body.split("\n\n").filter(|p| !p.is_empty()) {
                            let mut text = egui::text::LayoutJob::default();
                            for (i, part) in paragraph.split("**").enumerate() {
                                let emphasis = i % 2 == 1;
                                text.append(
                                    part,
                                    0.,
                                    egui::TextFormat {
                                        font_id: egui::FontId::proportional(15.5),
                                        color: if emphasis { pal.accent } else { pal.text },
                                        ..Default::default()
                                    },
                                );
                            }
                            ui.add(egui::Label::new(text).wrap().selectable(true));
                            ui.add_space(5.);
                        }
                        ui.separator();
                        ui.label(RichText::new("Source").size(14.).color(pal.text_secondary));
                        ui.add(
                            egui::Label::new(
                                RichText::new(&path).size(13.).color(pal.text_secondary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        ui.add_space(4.);
                        let links = self.scene.related(&path);
                        if !links.is_empty() {
                            ui.strong("Linked in this selection");
                        }
                        for related in links {
                            if ui.link(&related.title).clicked() {
                                change = Some(related.path.clone());
                            }
                        }
                        if ui
                            .button("Open original in Memories")
                            .on_hover_text(
                                "Leave the lens to see all links, edit or review history",
                            )
                            .clicked()
                        {
                            *action = Some(Action::Original(path));
                        }
                    });
                if let Some(path) = change {
                    self.selected = Some(path);
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    fn keyboard(&mut self, ctx: &Context, open: &mut Option<String>) -> bool {
        let ix = self.index.as_ref().unwrap();
        let mut jump = false;
        if !ctx.wants_keyboard_input() {
            let (prev, next, enter, back) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            if back {
                self.selected = None;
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
                    *open = Some(ix.entries[self.ids[i]].note.path.clone());
                }
            }
        }
        jump
    }

    #[allow(clippy::too_many_arguments)]
    fn results(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        list: egui::Rect,
        jump: bool,
        hovered: Option<String>,
        open: &mut Option<String>,
        action: &mut Option<Action>,
    ) {
        if self.selected.is_some() {
            self.scene.list_hover = None;
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(list)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(list.intersect(ui.clip_rect()));
                    self.detail(ui, pal, action);
                },
            );
            return;
        }
        let ix = self.index.as_ref().unwrap();
        let mut omit = None;
        let mut hover_list = None;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(list)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(list.intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.y = 2.;
                const ROW: f32 = 59.;
                let mut scroll = ScrollArea::vertical().id_salt((
                    "lens_results",
                    self.filter.scope.label(),
                    &self.filter.domain,
                    &self.filter.query,
                ));
                if jump {
                    let y = self.cursor.unwrap_or(0) as f32 * (ROW + ui.spacing().item_spacing.y);
                    scroll = scroll.vertical_scroll_offset((y - list.height() * 0.4).max(0.));
                }
                scroll.auto_shrink([false, false]).show_rows(
                    ui,
                    ROW,
                    self.ids.len(),
                    |ui, rows| {
                        for r in rows {
                            let e = &ix.entries[self.ids[r]];
                            let path = &e.note.path;
                            let hot = self.cursor == Some(r)
                                || self.selected.as_ref() == Some(path)
                                || hovered.as_ref() == Some(path);
                            let col =
                                galaxy::color(self.filter.domain.as_ref().unwrap_or(&e.domains[0]));
                            ui.push_id(path, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.;
                                    let (rect, b) = ui.allocate_exact_size(
                                        vec2((ui.available_width() - 63.).max(48.), ROW),
                                        egui::Sense::click(),
                                    );
                                    let sub = format!(
                                        "{} · {} · {}",
                                        e.domains.join(" / "),
                                        e.scope.label(),
                                        e.note.assistant.as_deref().unwrap_or("Local")
                                    );
                                    b.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            true,
                                            format!("{} · {sub}", e.note.display_title),
                                        )
                                    });
                                    let paint = ui.painter();
                                    let lit = hot || b.hovered() || b.has_focus();
                                    if lit {
                                        paint.rect_filled(
                                            rect.shrink2(vec2(0., 2.)),
                                            5.,
                                            if b.is_pointer_button_down_on() {
                                                ui.visuals().selection.bg_fill
                                            } else {
                                                pal.surface_hover
                                            },
                                        );
                                    }
                                    if self.cursor == Some(r) {
                                        paint.rect_stroke(
                                            rect.shrink(1.),
                                            5.,
                                            ui.visuals().selection.stroke,
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    paint.hline(
                                        rect.left()..=rect.right() + 63.,
                                        rect.bottom(),
                                        egui::Stroke::new(1_f32, pal.border),
                                    );
                                    paint.circle_filled(
                                        rect.left_center() + vec2(10., -10.),
                                        3.5,
                                        col,
                                    );
                                    let x = rect.left_center() + vec2(23., 0.);
                                    theme::clipped(
                                        ui,
                                        x - vec2(0., 11.),
                                        rect.width() - 26.,
                                        &e.note.display_title,
                                        15.,
                                        if lit { pal.accent } else { pal.text },
                                    );
                                    theme::clipped(
                                        ui,
                                        x + vec2(0., 11.),
                                        rect.width() - 26.,
                                        &sub,
                                        13.,
                                        pal.text_secondary,
                                    );
                                    theme::focus_ring(ui, &b);
                                    let b = b.on_hover_text(format!(
                                        "{}\n{}\n{}\n{}",
                                        e.note.display_title, path, sub, e.evidence
                                    ));
                                    if b.clicked() {
                                        *open = Some(path.clone());
                                    }
                                    if b.hovered() || b.has_focus() {
                                        hover_list = Some(path.clone());
                                    }
                                    if ui
                                        .button("Omit")
                                        .on_hover_text(format!(
                                    "Omit {} from this selection. The original stays in the vault.",
                                    e.note.display_title
                                ))
                                        .clicked()
                                    {
                                        omit = Some(path.clone());
                                    }
                                });
                            });
                        }
                    },
                );
            },
        );
        if self.scene.list_hover != hover_list {
            self.scene.list_hover = hover_list;
            ui.ctx().request_repaint();
        }
        if let Some(path) = omit {
            self.filter.omitted.insert(path);
            ui.ctx().request_repaint();
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        pal: &ThemePalette,
        vault: &Vault,
        snapshot: &VaultSnapshot,
        placed: &[PlacedNode],
        paused: bool,
    ) -> Option<Action> {
        let mut action = None;
        self.index.get_or_insert_with(|| Index::load(vault));
        let mut open = None;
        egui::CentralPanel::default()
            .frame(Frame::new().inner_margin(Margin::symmetric(22, 14)))
            .show(ctx, |ui| {
                let wide = ui.available_width() >= 992.;
                ui.horizontal(|ui| {
                    self.controls(ui, pal);
                    self.refresh(snapshot, placed);
                    if wide {
                        self.actions(ui, pal, snapshot, placed, wide);
                    }
                });
                if !wide {
                    ui.horizontal(|ui| self.actions(ui, pal, snapshot, placed, wide));
                }
                let ix = self.index.as_ref().unwrap();
                let hint = if self.filter.scope == Scope::Universe {
                    "Choose a project or scope to enable copying."
                } else if self.preview.is_some() {
                    "Review the exact text before copying. Links are omitted. Nothing is sent automatically."
                } else {
                    "Only listed memories enter the preview. Omit removes a memory from this selection."
                };
                let withheld = if ix.withheld > 0 {
                    format!("   ·   {} withheld across the vault", ix.withheld)
                } else {
                    String::new()
                };
                ui.label(RichText::new(format!("{hint}{withheld}")).size(13.5).color(pal.text_secondary))
                    .on_hover_text("Inactive, ambiguous or unconfirmed notes stay available in Memories.");
                ui.separator();
                if let Some(text) = self.preview.as_ref() {
                    ui.horizontal_wrapped(|ui| {
                        if theme::primary(ui, "Copy reviewed context").clicked() {
                            // Re-read even if a file watcher event was missed.
                            if Index::load(vault).preview(&self.filter).as_ref() == Some(text) {
                                ctx.copy_text(text.clone());
                                action = Some(Action::Copied);
                            } else {
                                action = Some(Action::Changed);
                            }
                        }
                        ui.label(format!("{}   ·   {} characters", memory_count(self.ids.len()), text.chars().count()));
                    });
                    ui.add_space(6.);
                    ScrollArea::vertical()
                        .id_salt(("lens_preview", &self.filter.query, &self.filter.domain, self.filter.scope.label()))
                        .show(ui, |ui| {
                            ui.set_max_width(980.);
                            ui.add(
                                egui::Label::new(RichText::new(text).font(egui::FontId::monospace(15.)).color(pal.text))
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                    return;
                }
                let mut full = ui.available_rect_before_wrap();
                let rule = egui::Stroke::new(1_f32, pal.border);
                if wide {
                    let mut rail = full;
                    rail.max.x = rail.min.x + 175.;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rail), |ui| {
                        ui.set_clip_rect(rail.expand(3.).intersect(ui.clip_rect()));
                        ui.horizontal(|ui| {
                            ui.set_height(31.);
                            ui.label(RichText::new("Domains").size(17.).color(pal.text));
                        });
                        self.legend(ui, pal);
                    });
                    ui.painter().vline(rail.right() + 13., rail.y_range(), rule);
                    full.min.x = rail.right() + 30.;
                    self.refresh(snapshot, placed);
                }
                if self.ids.is_empty() {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| {
                        ui.label("No matching memories. Change the project or clear the filters.");
                    });
                    return;
                }
                let jump = self.keyboard(ctx, &mut open);
                let ix = self.index.as_ref().unwrap();
                let mut list = full;
                let mut hovered = None;
                if full.width() > 530. && full.height() > 150. {
                    list.min.x = full.right() - (ui.ctx().screen_rect().width() * 0.275).clamp(262., 390.);
                    ui.painter().vline(list.left() - 14., list.y_range(), rule);
                    let mut rect = full;
                    rect.max.x = list.left() - 29.;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.;
                            if !wide {
                                ui.spacing_mut().button_padding.x = 7.;
                            }
                            for (brain, label) in [(false, "Galaxies"), (true, "Brain")] {
                                if theme::choice(ui, self.scene.brain == brain, label).clicked() {
                                    self.scene.brain = brain;
                                }
                            }
                            ui.add_space(8.);
                            if ui.button("Reset view").clicked() {
                                self.scene.reset();
                            }
                            if ui.button("Highlight on Home").clicked() {
                                action = Some(Action::Map(self.ids.iter().map(|i| ix.entries[*i].note.path.clone()).collect()));
                            }
                        });
                        let result = self.scene.draw(
                            ui,
                            ui.available_rect_before_wrap(),
                            self.selected
                                .as_deref()
                                .or_else(|| self.cursor.map(|i| ix.entries[self.ids[i]].note.path.as_str())),
                            paused,
                            pal,
                        );
                        hovered = result.hovered;
                        if let Some(path) = result.clicked {
                            open = Some(path);
                        }
                    });
                }
                if self.selected.is_none() {
                    ui.painter().text(
                        list.left_top() + vec2(0., 15.),
                        egui::Align2::LEFT_CENTER,
                        memory_count(self.ids.len()),
                        egui::FontId::proportional(17.),
                        pal.text,
                    );
                    list.min.y += 35.;
                }
                self.results(ui, pal, list, jump, hovered, &mut open, &mut action);
            });
        if let Some(p) = open {
            self.selected = Some(p);
            self.scene.list_hover = None;
            self.cursor = None;
            ctx.request_repaint();
        }
        action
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
                        _ => "Galaxies",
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
