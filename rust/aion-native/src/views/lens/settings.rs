//! Full-window preferences and workspace navigation. The scene is never painted here.
mod controls;
use super::{galaxy::Form, workspace::section, *};
use crate::{sculpture::BrainPalette, theme::AppTheme, views::AppView};
use aion_core::{automatic, embeddings, history, VaultMode};
use controls::*;
use egui::{pos2, Color32, Rect, Ui};

pub enum Preference {
    Switch(VaultMode),
    ChooseFolder,
    Theme(AppTheme),
    Palette(BrainPalette),
    Paused(bool),
    Grouped(bool),
    Toast(String, bool),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    General,
    Appearance,
    Graph,
    Keys,
    Memories,
    Projects,
    Assistants,
    Activity,
    Tools,
}

use Page::*;
const SECTIONS: &[(&str, &[Page])] = &[
    ("Preferences", &[General, Appearance, Graph, Keys]),
    ("Workspace", &[Memories, Projects, Assistants, Activity]),
    ("System", &[Tools]),
];

impl Page {
    fn title(self) -> &'static str {
        match self {
            General => "General",
            Appearance => "Appearance",
            Graph => "Graph",
            Keys => "Keyboard shortcuts",
            Memories => "Memories",
            Projects => "Projects & universes",
            Assistants => "Assistants",
            Activity => "Activity",
            Tools => "Tools & data",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            General => "\u{e713}",
            Appearance => "\u{e790}",
            Graph => "\u{e774}",
            Keys => "\u{e765}",
            Memories => "\u{e8a5}",
            Projects => "\u{e8b7}",
            Assistants => "\u{e716}",
            Activity => "\u{e81c}",
            Tools => "\u{e90f}",
        }
    }
    fn subtitle(self) -> &'static str {
        match self {
            General => "Choose where Aion stores memories and how it organizes them.",
            Appearance => "Customize the interface, brain colors and motion.",
            Graph => "Adjust connections, camera movement and recorded activity.",
            Keys => "Use these shortcuts from the home view.",
            Memories => "Find an existing memory or write a new one.",
            Projects => "Choose which memories appear on the map and in search results.",
            Assistants => "Manage your profile and connect assistants to your vault.",
            Activity => "Review past activity, decisions and saved versions.",
            Tools => "Explore sources, ask questions and export selected context.",
        }
    }
    fn matches(self, query: &str) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let keywords = match self {
            General => "shared starter memory vault location choose folder switch smart auto-memory automatic capture paste local history versions grouping tags project related notes",
            Appearance => "interface theme workspace midnight spruce plum brain palette spectrum rose ocean amber pause floating reduce reduced motion animation",
            Graph => "domain group assistant node glow linked paths threads timeline dates range camera zoom reset view rotate auto-rotate rotation speed time travel context lens",
            Keys => "keys keyboard shortcuts hotkeys zoom drag orbit pan ctrl escape",
            Memories => "browse recent new memory search ctrl k",
            Projects => "scope domain focus mode project notes groups tag rules organize",
            Assistants => "profile identity connections handoffs",
            Activity => "overview version history decisions dashboard",
            Tools => "visual ask aion topic waves charts review export context sources archive import search model offline ram backup about",
        };
        let terms = format!("{} {}", self.title().to_lowercase(), keywords);
        query
            .split_whitespace()
            .all(|q| terms.contains(&q.to_lowercase()))
    }
}

#[derive(Default)]
pub(super) struct Hub {
    pub(super) open: bool,
    pub(super) page: Page,
    query: String,
    entered: Option<f64>,
    theme: AppTheme,
    shared: bool,
    starter: bool,
    ram: f64,
}

impl Hub {
    pub(super) fn open(&mut self) {
        self.page = General;
        self.entered = None;
        self.query.clear();
        self.open = true;
    }
    pub(super) fn close(&mut self) {
        self.open = false;
        self.query.clear();
    }

    fn navigation(&mut self, ui: &mut Ui, mode: VaultMode) -> bool {
        let full = ui.max_rect();
        let compact = full.height() < 640.;
        let height = if compact { 33. } else { 37. };
        let top = if compact { 12. } else { 18. };
        let search = Rect::from_min_size(full.min + vec2(9., top), vec2(full.width() - 18., 39.));
        let edit = egui::Id::new("search-settings");
        if ui.is_enabled() && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
            ui.memory_mut(|m| m.request_focus(edit));
        }
        let focus = ui.memory(|m| m.has_focus(edit));
        ui.painter().rect(
            search,
            20,
            HOVER,
            egui::Stroke::new(1_f32, if focus { BLUE } else { Color32::from_gray(61) }),
            egui::StrokeKind::Inside,
        );
        icon(
            ui,
            search.left_center() + vec2(20., 0.),
            "\u{e721}",
            14.,
            MUTED,
        );
        let field = Rect::from_min_max(search.min + vec2(34., 6.), search.max - vec2(31., 5.));
        let response = ui.put(
            field,
            egui::TextEdit::singleline(&mut self.query)
                .id(edit)
                .frame(false)
                .font(egui::FontId::proportional(15.5))
                .hint_text(RichText::new("Search settings").color(MUTED))
                .desired_width(field.width()),
        );
        response
            .ctx
            .accesskit_node_builder(response.id, |n| n.set_label("Search settings"));
        if !self.query.is_empty()
            && close(
                ui,
                Rect::from_center_size(search.right_center() - vec2(19., 0.), vec2(22., 22.)),
                "Clear search",
            )
        {
            self.query.clear();
            response.request_focus();
        }
        let term = self.query.trim();
        let best = SECTIONS
            .iter()
            .flat_map(|(_, pages)| pages.iter().copied())
            .filter(|p| p.matches(term))
            .min_by_key(|p| !p.title().to_lowercase().starts_with(&term.to_lowercase()));
        if response.changed() && !term.is_empty() {
            if let Some(page) = best {
                self.page = page;
            }
        }
        let footer = if compact { 51. } else { 67. };
        let area = Rect::from_min_max(
            pos2(full.left() + 8., search.bottom() + 9.),
            full.right_bottom() - vec2(8., footer + 4.),
        );
        section(ui, area, |ui| {
            ScrollArea::vertical()
                .id_salt("settings-navigation")
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (label, pages) in SECTIONS {
                        if !pages.iter().any(|p| p.matches(term)) {
                            continue;
                        }
                        ui.add_space(if compact { 3. } else { 8. });
                        ui.horizontal(|ui| {
                            ui.add_space(9.);
                            ui.label(
                                RichText::new(label.to_uppercase())
                                    .font(title_font(ui, 12.5))
                                    .strong()
                                    .color(MUTED),
                            );
                        });
                        ui.add_space(3.);
                        for &page in *pages {
                            if page.matches(term) && nav(ui, page, self.page == page, height) {
                                self.page = page;
                            }
                        }
                    }
                    if best.is_none() {
                        ui.label(RichText::new("No matching settings").color(MUTED));
                    }
                });
        });
        let y = full.bottom() - footer;
        ui.painter()
            .hline(full.x_range(), y, egui::Stroke::new(1_f32, EDGE));
        let center = pos2(full.left() + 31., y + footer * 0.5);
        ui.painter().circle_filled(center, 17., EDGE);
        icon(ui, center, "\u{e8b7}", 16., INK);
        ui.painter().text(
            center + vec2(27., -10.),
            egui::Align2::LEFT_CENTER,
            if mode == VaultMode::Shared {
                "Shared vault"
            } else {
                "Starter vault"
            },
            egui::FontId::proportional(15.),
            INK,
        );
        ui.painter().text(
            center + vec2(27., 9.),
            egui::Align2::LEFT_CENTER,
            "Current workspace",
            egui::FontId::proportional(13.),
            MUTED,
        );
        best.is_some()
    }
}

impl Lens {
    pub fn configure_settings(&mut self, theme: AppTheme, shared: bool, starter: bool, ram: f64) {
        self.hub.theme = theme;
        self.hub.shared = shared;
        self.hub.starter = starter;
        self.hub.ram = ram;
    }
    pub fn settings_open(&self) -> bool {
        self.hub.open
    }

    pub(super) fn settings_page(
        &mut self,
        ctx: &Context,
        vault: &Vault,
        snap: &VaultSnapshot,
        action: &mut Option<Action>,
    ) {
        let now = ctx.input(|i| i.time);
        let start = *self.hub.entered.get_or_insert(now);
        let progress = if self.scene.reduced {
            1.
        } else {
            ((now - start) / 0.18).clamp(0., 1.) as f32
        };
        let ease = 1. - (1. - progress).powi(3);
        if progress < 1. {
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                if self.blocked {
                    ui.disable();
                }
                let full = ui.available_rect_before_wrap();
                let side = (full.width() * 0.218).clamp(210., 280.);
                let rail = Rect::from_min_size(full.min, vec2(side, full.height()));
                ui.painter()
                    .rect_filled(rail, 0, Color32::from_rgb(18, 18, 21));
                ui.visuals_mut().override_text_color = Some(INK);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = HOVER;
                ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::from_gray(51);
                ui.visuals_mut().selection.bg_fill = Color32::from_rgb(28, 74, 145);
                ui.spacing_mut().button_padding = vec2(12., 6.);
                let mut found = false;
                section(ui, rail, |ui| found = self.hub.navigation(ui, snap.mode));
                let exit =
                    Rect::from_center_size(full.right_top() + vec2(-36., 37.), vec2(36., 36.));
                if close(ui, exit, "Back to home") {
                    self.go_home();
                    return;
                }
                let main = Rect::from_min_max(rail.right_top(), full.max);
                let width = (main.width() - 89.).min(780.);
                let left = (main.center().x - width * 0.5).min(exit.left() - width - 10.);
                let compact = full.height() < 735.;
                let page = self.hub.page;
                let content =
                    Rect::from_min_max(pos2(main.left(), main.top() + 7. * (1. - ease)), main.max);
                section(ui, content, |ui| {
                    ui.set_opacity(ease);
                    ScrollArea::vertical()
                        .id_salt(("settings-content", page.title(), found))
                        .show(ui, |ui| {
                            ui.add_space(if compact { 18. } else { 31. });
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.;
                                ui.add_space(left - main.left() - 8.);
                                ui.vertical(|ui| {
                                    ui.set_width(width);
                                    ui.spacing_mut().item_spacing.y = 3.;
                                    if found {
                                        self.page_content(ui, vault, snap, action);
                                    } else {
                                        ui.label(RichText::new("No results").size(25.).strong());
                                        let hint =
                                            "Try another term, such as vault, motion or search.";
                                        ui.label(RichText::new(hint).size(16.).color(MUTED));
                                    }
                                    ui.add_space(36.);
                                });
                            });
                        });
                });
            });
    }

    fn page_content(
        &mut self,
        ui: &mut Ui,
        vault: &Vault,
        snap: &VaultSnapshot,
        action: &mut Option<Action>,
    ) {
        let page = self.hub.page;
        ui.label(
            RichText::new(page.title())
                .font(title_font(ui, 25.))
                .strong()
                .color(INK),
        );
        ui.add_space(3.);
        ui.add(egui::Label::new(RichText::new(page.subtitle()).size(16.).color(MUTED)).wrap());
        match page {
            General => self.general(ui, vault, snap, action),
            Appearance => self.appearance(ui, action),
            Graph => self.graph_settings(ui),
            Keys => shortcuts(ui),
            _ => self.workspace_settings(ui, page, action),
        }
    }

    fn general(
        &mut self,
        ui: &mut Ui,
        vault: &Vault,
        snap: &VaultSnapshot,
        action: &mut Option<Action>,
    ) {
        use Preference::*;
        heading(ui, "Memory vault");
        let both = (self.hub.shared || snap.mode == VaultMode::Shared)
            && (self.hub.starter || snap.mode == VaultMode::Starter);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.;
            let w = if both {
                (ui.available_width() - 14.) * 0.5
            } else {
                ui.available_width()
            };
            for (mode, name, hint, glyph, available) in [
                (
                    VaultMode::Shared,
                    "Shared vault",
                    "Keep notes and handoffs together across assistants.",
                    "\u{e716}",
                    self.hub.shared,
                ),
                (
                    VaultMode::Starter,
                    "Starter vault",
                    "Explore Aion with a separate set of local notes.",
                    "\u{e8b7}",
                    self.hub.starter,
                ),
            ] {
                let selected = snap.mode == mode;
                if (selected || available) && card(ui, w, name, hint, glyph, selected) && !selected
                {
                    *action = Some(Action::Preference(Switch(mode)));
                }
            }
        });
        ui.add_space(10.);
        let folder = std::path::Path::new(&snap.vault_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&snap.vault_path);
        group(ui, |ui| {
            let location = ui.scope(|ui| {
                row(ui, "Vault location", folder, 150., |ui| {
                    if ui
                        .button(RichText::new("Choose folder…").size(15.))
                        .clicked()
                    {
                        *action = Some(Action::Preference(ChooseFolder));
                    }
                })
            });
            location.response.on_hover_text(&snap.vault_path);
        });
        heading(ui, "Capture & history");
        group(ui, |ui| {
            if vault.mode() == VaultMode::Shared {
                let auto = automatic::is_enabled(vault);
                if toggle(
                    ui,
                    "Smart Auto-Memory",
                    "Capture notes from assistants or paste with Ctrl+V.",
                    auto,
                ) {
                    *action = Some(feedback(
                        automatic::set_enabled(vault, !auto),
                        "Smart Auto-Memory",
                        !auto,
                    ));
                }
                line(ui);
            }
            let hist = history::is_enabled(vault);
            if toggle(
                ui,
                "Local version history",
                "Save a snapshot of each note before editing.",
                hist,
            ) {
                *action = Some(feedback(
                    history::set_enabled(vault, !hist),
                    "Version history",
                    !hist,
                ));
            }
        });
        heading(ui, "Organization");
        group(ui, |ui| {
            let grouped = self.scene.brain.grouped;
            if toggle(
                ui,
                "Group related notes",
                "Bring notes with shared projects or tags together.",
                grouped,
            ) {
                *action = Some(Action::Preference(Grouped(!grouped)));
            }
        });
    }

    fn appearance(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        heading(ui, "Interface theme");
        group(ui, |ui| {
            row(ui, "Workspace", "", 284., |ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                for t in AppTheme::ALL.into_iter().rev() {
                    if pill(ui, t.label(), self.hub.theme == t) {
                        *action = Some(Action::Preference(Preference::Theme(t)));
                    }
                }
            });
        });
        heading(ui, "Brain palette");
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let w = (ui.available_width() - 24.) / 4.;
            for p in BrainPalette::ALL {
                let active = p == self.scene.brain.palette;
                let (r, response) = ui.allocate_exact_size(vec2(w, 78.), egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::RadioButton,
                        response.enabled(),
                        active,
                        p.name(),
                    )
                });
                let edge = if active || response.has_focus() {
                    BLUE
                } else {
                    EDGE
                };
                let fill = if active {
                    Color32::from_rgb(8, 16, 32)
                } else if response.hovered() {
                    HOVER
                } else {
                    Color32::BLACK
                };
                ui.painter().rect(
                    r,
                    12,
                    fill,
                    egui::Stroke::new(1_f32, edge),
                    egui::StrokeKind::Inside,
                );
                for (i, [red, green, blue]) in p.colors()[..4].iter().enumerate() {
                    let color = Color32::from_rgb(
                        (red * 255.) as u8,
                        (green * 255.) as u8,
                        (blue * 255.) as u8,
                    );
                    ui.painter().circle_filled(
                        r.center() + vec2((i as f32 - 1.5) * 14., -11.),
                        6.,
                        color,
                    );
                }
                ui.painter().text(
                    r.center() + vec2(0., 13.),
                    egui::Align2::CENTER_CENTER,
                    p.name(),
                    egui::FontId::proportional(15.),
                    INK,
                );
                if response.clicked() {
                    *action = Some(Action::Preference(Preference::Palette(p)));
                }
            }
        });
        heading(ui, "Motion");
        group(ui, |ui| {
            let paused = self.scene.brain.paused;
            if toggle(
                ui,
                "Pause floating motion",
                "Keep the brain still between interactions.",
                paused,
            ) {
                *action = Some(Action::Preference(Preference::Paused(!paused)));
            }
            line(ui);
            let system = theme::system_reduced_motion();
            ui.add_enabled_ui(!system, |ui| {
                if toggle(
                    ui,
                    "Reduce motion",
                    if system {
                        "Controlled by Windows animation settings."
                    } else {
                        "Limit automatic movement and page transitions."
                    },
                    self.scene.reduced,
                ) {
                    self.scene.reduced = !self.scene.reduced;
                    if self.scene.reduced {
                        self.travel.pause();
                    }
                    *action = Some(Action::Reduced(self.scene.reduced));
                }
            });
        });
    }

    fn graph_settings(&mut self, ui: &mut Ui) {
        heading(ui, "Display");
        group(ui, |ui| {
            row(ui, "Group by", "", 200., |ui| {
                if pill(ui, "Assistant", self.scene.by_assistant) {
                    self.scene.by_assistant = true;
                }
                if pill(ui, "Domain", !self.scene.by_assistant) {
                    self.scene.by_assistant = false;
                }
            });
            for (title, value) in [
                ("Timeline dates in Context Lens", &mut self.scene.labels),
                ("Linked paths", &mut self.scene.threads),
                ("Node glow", &mut self.scene.glow),
            ] {
                line(ui);
                if toggle(ui, title, "", *value) {
                    *value = !*value;
                }
            }
        });
        heading(ui, "Camera");
        group(ui, |ui| {
            row(ui, "Zoom", "", 271., |ui| {
                if ui.button("Reset view").clicked() {
                    self.scene.reset();
                }
                if ui.button("Zoom in").clicked() {
                    self.scene.zoom(1.25);
                }
                if ui.button("Zoom out").clicked() {
                    self.scene.zoom(0.8);
                }
            });
            ui.add_enabled_ui(!self.scene.reduced, |ui| {
                line(ui);
                if toggle(
                    ui,
                    "Auto-rotate",
                    if self.scene.reduced {
                        "Reduce motion is on in Appearance."
                    } else {
                        ""
                    },
                    self.scene.rotate,
                ) {
                    self.scene.rotate = !self.scene.rotate;
                }
                line(ui);
                row(ui, "Rotation speed", "", 220., |ui| {
                    let r = ui.add(egui::Slider::new(&mut self.scene.speed, 0.1..=2.0).suffix("×"));
                    r.ctx
                        .accesskit_node_builder(r.id, |n| n.set_label("Rotation speed"));
                });
            });
        });
        if self.scene.form != Form::Timeline || self.traveling {
            heading(ui, "Time travel");
            group(ui, |ui| {
                if self.scene.form != Form::Timeline
                    && toggle(
                        ui,
                        "Time travel in this view",
                        "Explore the graph by recorded activity.",
                        self.traveling,
                    )
                {
                    self.set_travel(!self.traveling);
                }
                if self.traveling {
                    ui.add_space(10.);
                    if !self.time_dirty && !self.travel.days().is_empty() {
                        self.range_picker(ui);
                        ui.label(RichText::new(self.travel.notice()).size(13.5).color(MUTED));
                    } else {
                        ui.label("No recorded dates in this selection.");
                    }
                    ui.add_space(10.);
                }
            });
        }
        let n = self.index.as_ref().unwrap().withheld;
        if n > 0 {
            ui.label(RichText::new(format!("{n} withheld across the vault")).color(MUTED))
                .on_hover_text("Inactive or unconfirmed notes remain available in Memories.");
        }
    }

    fn workspace_settings(&mut self, ui: &mut Ui, page: Page, action: &mut Option<Action>) {
        match page {
            Memories => {
                heading(ui, "Library");
                group(ui, |ui| {
                    if command(ui, "Browse & recent", "") {
                        *action = Some(Action::Navigate(AppView::Memories));
                    }
                    line(ui);
                    if command(ui, "Search", "Ctrl+K") {
                        self.focus_search();
                        *action = Some(Action::Navigate(AppView::Lens));
                    }
                    line(ui);
                    if command(ui, "New memory", "") {
                        *action = Some(Action::New);
                    }
                });
            }
            Projects => {
                heading(ui, "Project scope");
                self.pick_scope(ui, ui.available_width() - 2.);
                heading(ui, "Workspace");
                group(ui, |ui| {
                    if command(ui, "Focus mode", "") {
                        *action = Some(Action::Navigate(AppView::Lens));
                    }
                    line(ui);
                    if command(ui, "Project notes", "") {
                        *action = Some(Action::Navigate(AppView::Projects));
                    }
                    line(ui);
                    if command(ui, "Groups & tag rules", "") {
                        *action = Some(Action::Navigate(AppView::Organize));
                    }
                });
                heading(ui, "Universes");
                if self.filter.domain.is_some() && ui.button("All domains").clicked() {
                    self.filter.domain = None;
                }
                for (domain, count) in self.counts.clone() {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(12., 16.), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(r.center(), 4., galaxy::color(&domain));
                        let active = self.filter.domain.as_ref() == Some(&domain);
                        if ui
                            .selectable_label(active, format!("{domain}    {count}"))
                            .clicked()
                        {
                            self.filter.domain = (!active).then_some(domain);
                        }
                    });
                }
            }
            Assistants => {
                heading(ui, "Connections");
                group(ui, |ui| {
                    if command(ui, "Profile & identity", "") {
                        *action = Some(Action::Navigate(AppView::Profile));
                    }
                    line(ui);
                    if command(ui, "Connections & handoffs", "") {
                        *action = Some(Action::Navigate(AppView::Connect));
                    }
                });
            }
            Activity => {
                heading(ui, "History");
                group(ui, |ui| {
                    if command(ui, "Activity overview", "") {
                        *action = Some(Action::Navigate(AppView::Activity));
                    }
                    line(ui);
                    if command(ui, "Version history", "") {
                        *action = Some(Action::History);
                    }
                    line(ui);
                    if command(ui, "Decisions", "") {
                        self.reset_focus();
                        self.filter.domain = Some("Decisions".into());
                        *action = Some(Action::Navigate(AppView::Lens));
                    }
                });
            }
            Tools => {
                heading(ui, "Tools");
                group(ui, |ui| {
                    if command(ui, "Visual Ask Aion", "Ctrl+J") {
                        self.focus_ask = true;
                        *action = Some(Action::Navigate(AppView::Lens));
                    }
                    line(ui);
                    if command(ui, "Topic waves & charts", "") {
                        *action = Some(Action::Navigate(AppView::Explore));
                    }
                    line(ui);
                    if command(ui, "Review & export context", "") {
                        *action = Some(Action::Navigate(AppView::Lens));
                    }
                });
                heading(ui, "Data");
                group(ui, |ui| {
                    if command(ui, "Source archive", "") {
                        *action = Some(Action::Navigate(AppView::Sources));
                    }
                    line(ui);
                    if command(ui, "Import", "") {
                        *action = Some(Action::Import);
                    }
                });
                ui.label(RichText::new("Back up your vault outside Aion.").color(MUTED));
                heading(ui, "About Aion");
                let search = if embeddings::is_available() {
                    "Potion 8M · offline"
                } else {
                    "Keyword search · no local model"
                };
                ui.label(
                    RichText::new(format!(
                        "Native {} · Rust with wgpu · {:.1} MB RAM",
                        env!("CARGO_PKG_VERSION"),
                        self.hub.ram
                    ))
                    .color(MUTED),
                );
                ui.label(RichText::new(search).color(MUTED));
            }
            _ => unreachable!(),
        }
    }
}

fn feedback(result: Result<(), impl std::fmt::Display>, name: &str, value: bool) -> Action {
    Action::Preference(match result {
        Ok(()) => Preference::Toast(
            format!("{name} {}.", if value { "enabled" } else { "disabled" }),
            false,
        ),
        Err(e) => Preference::Toast(e.to_string(), true),
    })
}

fn shortcuts(ui: &mut Ui) {
    for (title, entries) in [
        (
            "Navigation",
            &[
                ("Search memories", "Ctrl+K"),
                ("Ask Aion", "Ctrl+J"),
                ("Find a setting", "Ctrl+F in Settings"),
                ("Back to home", "Esc"),
            ][..],
        ),
        (
            "Map",
            &[
                ("Orbit", "Drag"),
                ("Pan", "Shift+drag"),
                ("Zoom", "Scroll or + / −"),
                ("Reset brain", "Home or 0"),
                ("Select a note", "↑ / ↓"),
                ("Select a brain node", "Alt+↑ / ↓"),
                ("Open selection", "Enter"),
            ][..],
        ),
    ] {
        heading(ui, title);
        group(ui, |ui| {
            for (i, (name, key)) in entries.iter().enumerate() {
                if i > 0 {
                    line(ui);
                }
                row(ui, name, "", 170., |ui| {
                    Frame::NONE
                        .fill(HOVER)
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(*key).size(14.).color(INK));
                        });
                });
            }
        });
    }
}
