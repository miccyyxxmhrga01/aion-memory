//! The home canvas and its temporary controls share the Context Lens selection.
use super::{galaxy::Form, workspace::section, *};
use crate::views::AppView;
use egui::{pos2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Index,
    Memories,
    Projects,
    Assistants,
    Activity,
    Graph,
    Tools,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Index => "Settings",
            Self::Memories => "Memories",
            Self::Projects => "Projects & Universes",
            Self::Assistants => "Assistants",
            Self::Activity => "Activity",
            Self::Graph => "Graph",
            Self::Tools => "Tools & Data",
        }
    }
}

#[derive(Default)]
pub(super) struct Hub {
    open: bool,
    page: Page,
    entered: Option<f64>,
}

fn glass(ui: &Ui, rect: Rect, radius: u8) {
    ui.painter().rect(
        rect,
        radius,
        Color32::from_rgba_unmultiplied(14, 14, 16, 233),
        Stroke::new(1_f32, Color32::from_gray(50)),
        StrokeKind::Inside,
    );
}

fn symbol(ui: &Ui, at: Pos2, form: Option<Form>, ink: Color32) {
    let p = ui.painter();
    let pen = Stroke::new(1.35_f32, ink);
    let v = |x: f32, y: f32| at + vec2(x, y);
    match form {
        None => {
            let outline: Vec<_> = (0..32)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 32.;
                    let r = if i % 4 < 2 { 8.9 } else { 7. };
                    v(a.cos() * r, a.sin() * r)
                })
                .collect();
            p.add(egui::Shape::closed_line(outline, pen));
            p.circle_stroke(at, 3., pen);
        }
        Some(Form::Brain) => {
            for side in [-1., 1.] {
                let contour = [
                    (0., -5.),
                    (2., -7.),
                    (5., -6.),
                    (6., -4.),
                    (8., -2.),
                    (8., 2.),
                    (6., 4.),
                    (5., 6.),
                    (2., 7.),
                    (0., 5.),
                    (0., -5.),
                ];
                p.add(egui::Shape::line(
                    contour.map(|(x, y)| v(side * x, y)).to_vec(),
                    pen,
                ));
                p.line_segment([v(6. * side, -4.), v(4. * side, -2.)], pen);
                p.line_segment([v(6. * side, 4.), v(4. * side, 2.)], pen);
            }
        }
        Some(Form::Galaxy) => {
            let orbit: Vec<_> = (0..34)
                .map(|i| {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / 34.).sin_cos();
                    v(7.5 * c + 2. * s, -4.5 * c + 3.6 * s)
                })
                .collect();
            p.add(egui::Shape::closed_line(orbit, pen));
            p.circle_filled(at, 2., ink);
            p.circle_filled(v(-6., -5.5), 1.05, ink);
            p.circle_filled(v(6., 5.5), 1.05, ink);
        }
        Some(Form::Timeline) => {
            p.line_segment([v(-6., 0.), v(6., 0.)], pen);
            for (x, y) in [(-6., -4.), (0., 4.), (6., -4.)] {
                p.line_segment([v(x, 0.), v(x, y)], pen);
                p.circle_filled(v(x, y), 1.7, ink);
            }
        }
    }
}

// Keep all three names in the accessibility tree, including the selected form.
fn control(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    form: Option<Form>,
    selected: bool,
) -> egui::Response {
    let r = ui.interact(rect, ui.id().with(name), Sense::click());
    r.widget_info(|| {
        if form.is_some() {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, r.enabled(), selected, name)
        } else {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, r.enabled(), name)
        }
    });
    let focus = r.has_focus();
    let hover = r.hovered();
    let edge = if focus {
        245
    } else if selected {
        140
    } else if hover {
        102
    } else {
        48
    };
    let bg = if r.is_pointer_button_down_on() {
        47
    } else if hover {
        34
    } else if selected {
        13
    } else {
        0
    };
    let ink = Color32::from_gray(if selected || hover || focus { 255 } else { 222 });
    ui.painter().rect(
        rect,
        9,
        Color32::from_rgba_unmultiplied(
            bg,
            bg,
            bg,
            if selected || hover || form.is_none() {
                177
            } else {
                100
            },
        ),
        Stroke::new(if focus { 1.7_f32 } else { 1. }, Color32::from_gray(edge)),
        StrokeKind::Inside,
    );
    if let Some(f) = form {
        symbol(ui, rect.left_center() + vec2(21., 0.), Some(f), ink);
        ui.painter().text(
            rect.left_center() + vec2(39., 0.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(14.5),
            ink,
        );
        if selected {
            ui.painter()
                .circle_filled(rect.right_center() - vec2(13., 0.), 2.5, ink);
        }
    } else {
        symbol(ui, rect.center(), None, ink);
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn mode_card(full: Rect) -> Rect {
    Rect::from_center_size(full.right_center() - vec2(97., 0.), vec2(144., 146.))
}

fn switcher(ui: &mut Ui, rect: Rect, form: Form) -> Option<Form> {
    ui.painter().rect(
        rect,
        16,
        Color32::from_rgba_unmultiplied(159, 170, 187, 9),
        Stroke::new(0.86_f32, Color32::from_white_alpha(70)),
        StrokeKind::Inside,
    );
    let mut chosen = None;
    for (i, (mode, name)) in [
        (Form::Brain, "Brain"),
        (Form::Galaxy, "Galaxies"),
        (Form::Timeline, "Timeline"),
    ]
    .into_iter()
    .enumerate()
    {
        let row = Rect::from_min_size(
            rect.min + vec2(7., 7. + i as f32 * 46.),
            vec2(rect.width() - 14., 40.),
        );
        if control(ui, row, name, Some(mode), form == mode).clicked() {
            chosen = Some(mode);
        }
    }
    chosen
}

fn command(ui: &mut Ui, name: &str) -> bool {
    let response = ui.add(
        egui::Button::new(name)
            .min_size(vec2(ui.available_width(), 39.))
            .corner_radius(8.),
    );
    let a = response.rect.right_center() - vec2(18., 0.);
    ui.painter().add(egui::Shape::line(
        vec![a - vec2(2., 4.), a + vec2(2., 0.), a + vec2(-2., 4.)],
        Stroke::new(1.3_f32, Color32::from_gray(167)),
    ));
    response.clicked()
}

impl Lens {
    pub fn settings(&mut self) {
        self.selected = None;
        self.hub.open = true;
        self.hub.page = Page::Index;
        self.hub.entered = None;
        self.travel.pause();
    }

    pub fn go_home(&mut self) {
        self.preview = None;
        self.hub = Hub::default();
        self.selected = None;
        self.cursor = None;
        self.scene.list_hover = None;
        self.travel.pause();
    }

    pub fn show_paths(&mut self, paths: BTreeSet<String>) {
        self.go_home();
        self.highlighted = Some(paths);
        if self.index.is_some() {
            self.sync_selection();
        }
        self.scene.reset();
    }

    pub fn focus_question(&mut self) {
        self.go_home();
        self.focus_ask = true;
    }
    pub fn can_leave(&self) -> bool {
        self.preview.is_none() && self.selected.is_none()
    }
    pub fn wants_paste(&self) -> bool {
        !self.hub.open && self.selected.is_none()
    }

    fn select_form(&mut self, form: Form) {
        if self.scene.form != form {
            self.scene.form = form;
            self.cursor = None;
            self.scene.reset();
            self.set_travel(form == Form::Timeline);
        }
    }

    fn menu(&mut self, ui: &mut Ui, p: &ThemePalette, action: &mut Option<Action>) {
        use Page::*;
        let page = self.hub.page;
        ui.spacing_mut().button_padding = vec2(14., 8.);
        if ui
            .button(if page == Index {
                "‹  Back to home"
            } else {
                "‹  Settings"
            })
            .clicked()
        {
            if page == Index {
                self.go_home();
            } else {
                self.hub.page = Index;
                self.hub.entered = None;
            }
        }
        ui.add_space(20.);
        ui.label(
            RichText::new(page.title())
                .size(28.)
                .strong()
                .color(Color32::WHITE),
        );
        ui.add_space(16.);
        if page == Graph {
            self.inspector(ui, p, action);
            return;
        }
        ScrollArea::vertical()
            .id_salt(("settings-content", page.title()))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 7.;
                match page {
                    Index => {
                        for dest in [Memories, Projects, Assistants, Activity, Graph, Tools] {
                            match dest {
                                Memories => {
                                    ui.label(RichText::new("Workspace").strong().size(14.));
                                }
                                Graph => {
                                    ui.add_space(8.);
                                    ui.label(RichText::new("App & data").strong().size(14.));
                                }
                                _ => {}
                            }
                            if command(ui, dest.title()) {
                                self.hub.page = dest;
                                self.hub.entered = None;
                            }
                        }
                        ui.add_space(7.);
                        if command(ui, "Preferences") {
                            *action = Some(Action::Settings);
                        }
                    }
                    Memories => {
                        if command(ui, "Browse & recent") {
                            *action = Some(Action::Navigate(AppView::Memories));
                        }
                        if command(ui, "Search     Ctrl+K") {
                            self.focus_search();
                            *action = Some(Action::Navigate(AppView::Lens));
                        }
                        if command(ui, "New memory") {
                            *action = Some(Action::New);
                        }
                    }
                    Projects => {
                        self.pick_scope(ui, ui.available_width() - 10.);
                        if self.filter.domain.is_some() && ui.button("All domains").clicked() {
                            self.filter.domain = None;
                        }
                        ui.add_space(6.);
                        if command(ui, "Focus mode") {
                            *action = Some(Action::Navigate(AppView::Lens));
                        }
                        if command(ui, "Project notes") {
                            *action = Some(Action::Navigate(AppView::Projects));
                        }
                        if command(ui, "Groups & tag rules") {
                            *action = Some(Action::Navigate(AppView::Organize));
                        }
                        ui.add_space(10.);
                        for (domain, count) in self.counts.clone() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(12., 16.), Sense::hover());
                                ui.painter()
                                    .circle_filled(r.center(), 4., galaxy::color(&domain));
                                if ui
                                    .selectable_label(
                                        self.filter.domain.as_ref() == Some(&domain),
                                        format!("{domain}    {count}"),
                                    )
                                    .clicked()
                                {
                                    self.filter.domain = (self.filter.domain.as_ref()
                                        != Some(&domain))
                                    .then_some(domain);
                                }
                            });
                        }
                    }
                    Assistants => {
                        if command(ui, "Profile & identity") {
                            *action = Some(Action::Navigate(AppView::Profile));
                        }
                        if command(ui, "Connections & handoffs") {
                            *action = Some(Action::Navigate(AppView::Connect));
                        }
                    }
                    Activity => {
                        if command(ui, "Activity overview") {
                            *action = Some(Action::Navigate(AppView::Activity));
                        }
                        if command(ui, "Version history") {
                            *action = Some(Action::History);
                        }
                        if command(ui, "Decisions") {
                            self.reset_focus();
                            self.filter.domain = Some("Decisions".into());
                            *action = Some(Action::Navigate(AppView::Lens));
                        }
                    }
                    Tools => {
                        if command(ui, "Visual Ask Aion     Ctrl+J") {
                            self.focus_ask = true;
                            *action = Some(Action::Navigate(AppView::Lens));
                        }
                        if command(ui, "Topic waves & charts") {
                            *action = Some(Action::Navigate(AppView::Explore));
                        }
                        if command(ui, "Review & export context") {
                            *action = Some(Action::Navigate(AppView::Lens));
                        }
                        if command(ui, "Source archive") {
                            *action = Some(Action::Navigate(AppView::Sources));
                        }
                        if command(ui, "Import") {
                            *action = Some(Action::Import);
                        }
                        ui.add_space(8.);
                        ui.label(
                            RichText::new("Vault backup is handled outside the app.")
                                .color(p.text_secondary),
                        );
                        ui.label(format!(
                            "Native 0.3.0   ·   {:.0} MB RAM",
                            crate::memory_info::process_ram_mb()
                        ));
                    }
                    Graph => unreachable!(),
                }
            });
    }
}
impl Lens {
    fn edge_controls(&mut self, ui: &mut Ui, full: Rect) {
        let gear = Rect::from_min_size(full.right_top() + vec2(-62., 21.), vec2(40., 40.));
        if control(ui, gear, "Settings", None, false)
            .on_hover_text("Settings")
            .clicked()
        {
            self.settings();
        }
        let card = mode_card(full);
        if let Some(form) = switcher(ui, card, self.scene.form) {
            self.select_form(form);
            ui.ctx().request_repaint();
        }
    }

    fn settings_page(&mut self, ctx: &Context, p: &ThemePalette, action: &mut Option<Action>) {
        let now = ctx.input(|i| i.time);
        let start = *self.hub.entered.get_or_insert(now);
        let progress = if self.scene.reduced {
            1.
        } else {
            ((now - start) / 0.19).clamp(0., 1.) as f32
        };
        let ease = 1. - (1. - progress).powi(3);
        if progress < 1. {
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                let width = 680_f32.min(full.width() - 64.);
                let top = if full.height() < 620. { 16. } else { 36. };
                let area = Rect::from_min_size(
                    pos2(
                        full.center().x - width * 0.5,
                        full.top() + top + 10. * (1. - ease),
                    ),
                    vec2(width, full.height() - top - 14.),
                );
                section(ui, area, |ui| {
                    if self.blocked {
                        ui.disable();
                    }
                    ui.set_opacity(ease);
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_gray(16);
                    ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_gray(23);
                    ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::from_gray(33);
                    ui.visuals_mut().override_text_color = Some(Color32::from_gray(238));
                    self.menu(ui, p, action);
                });
            });
    }

    pub fn canvas(
        &mut self,
        ctx: &Context,
        p: &ThemePalette,
        vault: &Vault,
        snapshot: &VaultSnapshot,
        placed: &[PlacedNode],
        paused: bool,
    ) -> Option<Action> {
        self.scene.home = true;
        self.index.get_or_insert_with(|| Index::load(vault));
        self.refresh(snapshot, placed);
        let background = ctx.input(|i| !i.focused || i.viewport().minimized == Some(true));
        self.tick(ctx, vault, background || self.blocked || self.hub.open);
        let mut action = None;
        let mut open = None;
        let mut overlay = self.selected.is_some();
        if !self.blocked
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if overlay || self.hub.open {
                self.go_home();
            } else if self.cursor.take().is_some() {
                self.scene.list_hover = None;
            } else if self.focused() {
                self.reset_focus();
            } else {
                self.scene.reset();
            }
            overlay = false;
        }
        if self.hub.open {
            self.settings_page(ctx, p, &mut action);
            if action.is_some() && !matches!(action, Some(Action::Reduced(_))) {
                self.hub.open = false;
            }
            if !self.hub.open {
                ctx.request_repaint();
            }
            return action;
        }
        let enabled = !overlay && !self.blocked;
        if enabled && !ctx.wants_keyboard_input() {
            if self.scene.form != Form::Brain
                || ctx.input(|i| i.modifiers.alt || i.key_pressed(egui::Key::Enter))
            {
                self.keyboard(ctx, &mut open);
            }
            ctx.input(|i| {
                if self.scene.form == Form::Brain {
                    return;
                }
                use egui::Key;
                if i.key_pressed(Key::Num0) || i.key_pressed(Key::Home) {
                    self.scene.reset();
                }
                if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                    self.scene.zoom(1.25);
                }
                if i.key_pressed(Key::Minus) {
                    self.scene.zoom(0.8);
                }
                if i.key_pressed(Key::ArrowLeft) {
                    self.scene.turn(-0.12);
                }
                if i.key_pressed(Key::ArrowRight) {
                    self.scene.turn(0.12);
                }
            });
        }
        let slide = if self.scene.reduced || background {
            f32::from(overlay)
        } else {
            ctx.animate_bool_with_time(egui::Id::new("home-panel"), overlay, 0.19)
        };
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let full = ui.available_rect_before_wrap();
                let mut graph = full;
                let inset = if self.scene.reduced {
                    f32::from(self.traveling)
                } else {
                    ctx.animate_bool_with_time(
                        egui::Id::new("transport-inset"),
                        self.traveling,
                        0.38,
                    )
                };
                graph.max.y -= 72. * inset;
                if self.ids.is_empty() && !self.traveling {
                    ui.painter().text(
                        graph.center(),
                        Align2::CENTER_CENTER,
                        if self.scope_ids.is_empty() {
                            "No active memories"
                        } else {
                            "No matches in this scope"
                        },
                        FontId::proportional(15.),
                        p.text_secondary,
                    );
                }
                let cursor = self
                    .cursor
                    .and_then(|i| self.ids.get(i))
                    .map(|&id| self.index.as_ref().unwrap().entries[id].note.path.as_str());
                let selected = self.selected.as_deref().or(cursor);
                let pick = ui
                    .add_enabled_ui(enabled, |ui| {
                        if self.ids.is_empty() && !self.traveling {
                            return galaxy::Pick::default();
                        }
                        self.scene.draw(
                            ui,
                            graph,
                            selected,
                            paused || background || overlay || self.blocked,
                            p,
                        )
                    })
                    .inner;
                if pick.clicked.is_some() {
                    open = pick.clicked;
                }
                if let Some(path) = cursor {
                    if let Some(e) = self
                        .index
                        .as_ref()
                        .unwrap()
                        .entries
                        .iter()
                        .find(|e| e.note.path == path)
                    {
                        section(
                            ui,
                            Rect::from_min_size(graph.min + vec2(18., 72.), vec2(260., 75.)),
                            |ui| {
                                ui.label(&e.note.display_title);
                            },
                        );
                    }
                }
                if enabled {
                    self.edge_controls(ui, full);
                }
                if self.traveling {
                    let rect = Rect::from_center_size(
                        full.center_bottom() - vec2(0., 42.),
                        vec2(670_f32.min(full.width() - 36.), 62.),
                    );
                    section(ui, rect, |ui| {
                        if !enabled {
                            ui.disable();
                        }
                        self.transport(ui, p);
                    });
                }
                if slide > 0. {
                    ui.painter().rect_filled(
                        full,
                        0.,
                        Color32::from_black_alpha((96. * slide) as u8),
                    );
                    let width = 388_f32.min(full.width() * 0.48);
                    let height = full.height() - 32.;
                    let rect = Rect::from_min_size(
                        full.right_top() + vec2(12. - (width + 28.) * slide, 16.),
                        vec2(width, height),
                    );
                    if overlay
                        && !self.blocked
                        && ui
                            .interact(
                                Rect::from_min_max(full.min, pos2(rect.left(), full.bottom())),
                                ui.id().with("dismiss"),
                                Sense::click(),
                            )
                            .clicked()
                    {
                        self.go_home();
                    }
                    ui.scope(|ui| {
                        ui.set_opacity(slide);
                        glass(ui, rect, 18);
                        section(ui, rect.shrink(22.), |ui| {
                            if self.blocked || !overlay {
                                ui.disable();
                            }
                            self.detail(true, ui, p, &mut action);
                        });
                    });
                }
            });
        if let Some(path) = open {
            self.view_note(path);
            ctx.request_repaint();
        }
        if action.is_some() && !matches!(action, Some(Action::Reduced(_))) {
            self.hub.open = false;
        }
        if overlay != (self.hub.open || self.selected.is_some()) {
            ctx.request_repaint();
        }
        action
    }

    pub(super) fn range_picker(&mut self, ui: &mut Ui) {
        let (first, last) = self.travel.range();
        let (mut start, mut end) = (first, last);
        let days = self.travel.days();
        ui.horizontal(|ui| {
            for (label, index) in [("From", &mut start), ("To", &mut end)] {
                let range = if label == "From" {
                    0..=last
                } else {
                    first..=days.len() - 1
                };
                egui::ComboBox::from_id_salt(label)
                    .width(135.)
                    .selected_text(format!("{label} {}", days[*index]))
                    .show_ui(ui, |ui| {
                        for i in range {
                            ui.selectable_value(index, i, days[i].to_string());
                        }
                    });
            }
        });
        if (start, end) != (first, last) {
            self.travel.set_range(start, end);
            self.scene.sync_history(&self.travel, self.traveling);
            self.time_changed();
        }
    }

    fn transport(&mut self, ui: &mut Ui, p: &ThemePalette) {
        let Some(day) = self.travel.date() else {
            ui.centered_and_justified(|ui| ui.label("No dated activity in this selection"));
            return;
        };
        let (first, last) = self.travel.range();
        let mut next = self.travel.position();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 7.;
            for (text, label, enabled, delta) in [
                ("‹", "Previous recorded day", next > first, -1),
                (
                    if self.travel.playing() {
                        "Pause"
                    } else {
                        "Play"
                    },
                    "Play or pause timeline",
                    first < last,
                    0,
                ),
                ("›", "Next recorded day", next < last, 1),
            ] {
                let r = ui.add_enabled(enabled, egui::Button::new(text).min_size(vec2(33., 32.)));
                r.ctx
                    .accesskit_node_builder(r.id, |node| node.set_label(label));
                if r.on_hover_text(label).clicked() {
                    if delta == 0 {
                        self.travel.toggle(ui.input(|i| i.time));
                    } else {
                        self.travel.step(delta);
                    }
                    self.time_changed();
                    next = self.travel.position();
                }
            }
            ui.label(RichText::new(day.format("%b %e, %Y").to_string()).color(p.text))
                .on_hover_text(self.travel.notice());
            ui.spacing_mut().slider_width = (ui.available_width() - 7.).max(70.);
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_gray(63);
            ui.visuals_mut().widgets.inactive.fg_stroke.color = Color32::WHITE;
            ui.visuals_mut().slider_trailing_fill = true;
            let slider = ui.add_enabled(
                first < last,
                egui::Slider::new(&mut next, first..=last).show_value(false),
            );
            slider
                .ctx
                .accesskit_node_builder(slider.id, |n| n.set_label(format!("Recorded day, {day}")));
            if slider.changed() {
                self.travel.seek(next);
                self.time_changed();
            }
        });
        if self.travel.playing() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput};

    fn synthetic() -> (tempfile::TempDir, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for folder in ["Memories", "Sessions"] {
            std::fs::create_dir(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("Memory Index.md"), "# Synthetic").unwrap();
        for (name, project, created) in [
            ("One", "Atlas", "2026-04-01"),
            ("Two", "Atlas", "2026-04-02"),
            ("Other", "Boreal", "2026-04-03"),
            ("Unknown", "Atlas", "unknown"),
        ] {
            std::fs::write(root.join(format!("Memories/{name}.md")),format!("---\nproject: {project}\ncreated: {created}\ntags: [ui]\n---\n# {name}\n\nMargin [[Two]] [[Other]]")).unwrap();
        }
        let v = Vault::detect(root.to_path_buf(), None).unwrap();
        (dir, v)
    }

    #[test]
    fn home_accesskit_and_pointer_controls_are_available_at_125_percent() {
        let (_dir, v) = synthetic();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let snap = v.snapshot();
        let mut lens = Lens::default();
        lens.scene.reduced = true;
        let palette = theme::AppTheme::Night.palette();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(760., 560.));
        let draw = |lens: &mut Lens, events: Vec<Event>| {
            let mut input = RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.25);
            ctx.run(input, |ctx| {
                lens.canvas(ctx, &palette, &v, &snap, &[], false);
            })
        };
        let frame = draw(&mut lens, vec![]);
        let tree = frame.platform_output.accesskit_update.unwrap();
        let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, n)| n.label()).collect();
        for item in ["Settings", "Brain", "Galaxies", "Timeline"] {
            assert_eq!(
                labels.iter().filter(|v| **v == item).count(),
                1,
                "{labels:?}"
            );
        }
        for forbidden in ["New memory", "Recent", "Ask Aion", "Aion", "Tools", "Home"] {
            assert!(!labels.contains(&forbidden));
        }
        assert_eq!(ctx.pixels_per_point(), 1.25);
        let click = |lens: &mut Lens, pos: Pos2| {
            for pressed in [true, false] {
                draw(
                    lens,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        for (y, form) in [
            (280., Form::Galaxy),
            (326., Form::Timeline),
            (234., Form::Brain),
        ] {
            click(&mut lens, pos2(660., y));
            assert_eq!(lens.scene.form, form);
            draw(&mut lens, vec![]);
            assert_eq!(lens.traveling, form == Form::Timeline);
            assert_eq!(lens.ids.len(), if lens.traveling { 3 } else { 4 });
        }
        click(&mut lens, pos2(719., 41.));
        assert!(lens.hub.open);
        draw(&mut lens, vec![]);
        let page = draw(&mut lens, vec![]);
        let tree = page.platform_output.accesskit_update.unwrap();
        let controls = tree
            .nodes
            .iter()
            .filter_map(|(_, n)| n.label())
            .collect::<Vec<_>>();
        assert!(
            controls.contains(&"Back to home") || controls.contains(&"‹  Back to home"),
            "{controls:?}"
        );
        for name in ["Brain", "Galaxies", "Timeline"] {
            assert!(!controls.contains(&name));
        }
        // AccessKit reports local logical bounds, including at fractional DPI.
        let button = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some("Graph"))
            .unwrap()
            .1
            .bounds()
            .unwrap();
        click(
            &mut lens,
            pos2(
                (button.x0 + button.x1) as f32 * 0.5,
                (button.y0 + button.y1) as f32 * 0.5,
            ),
        );
        assert_eq!(lens.hub.page, Page::Graph);
    }

    #[test]
    fn scoped_timeline_and_home_highlighting_cannot_widen_a_pack() {
        let (_dir, v) = synthetic();
        let snap = v.snapshot();
        let mut lens = Lens::default();
        lens.project("Atlas".into());
        lens.index = Some(Index::load(&v));
        lens.filter.omitted.insert("Memories/Two.md".into());
        lens.refresh(&snap, &[]);
        lens.show_paths(BTreeSet::from([
            "Memories/One.md".into(),
            "Memories/Two.md".into(),
            "Memories/Other.md".into(),
        ]));
        assert_eq!(lens.paths(), BTreeSet::from(["Memories/One.md".into()]));
        lens.select_form(Form::Timeline);
        lens.tick(&Context::default(), &v, true);
        assert_eq!(lens.travel.days().len(), 1);
        lens.select_form(Form::Brain);
        lens.reset_focus();
        lens.go_home();
        assert_eq!(
            lens.paths(),
            BTreeSet::from(["Memories/One.md".into(), "Memories/Unknown.md".into()])
        );
        assert_eq!(lens.filter.scope, Scope::Project("Atlas".into()));
    }
}
