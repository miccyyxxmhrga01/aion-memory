//! The home canvas and its temporary controls share the Context Lens selection.
#[cfg(test)]
use super::settings::Page;
use super::{galaxy::Form, workspace::section, *};
use egui::{pos2, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};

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

impl Lens {
    pub fn settings(&mut self) {
        self.selected = None;
        self.hub.open();
        self.travel.pause();
    }

    pub fn go_home(&mut self) {
        self.preview = None;
        self.hub.close();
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
            self.settings_page(ctx, vault, snapshot, &mut action);
            if action.is_some()
                && !matches!(action, Some(Action::Reduced(_) | Action::Preference(_)))
            {
                self.hub.close();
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
        if action.is_some() && !matches!(action, Some(Action::Reduced(_) | Action::Preference(_))) {
            self.hub.close();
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
    #[test]
    fn settings_search_and_controls_share_one_page() {
        let (_dir, vault) = synthetic();
        let snap = vault.snapshot();
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut lens = Lens::default();
        lens.scene.reduced = true;
        lens.configure_settings(theme::AppTheme::Night, true, true, 200.);
        lens.settings();
        let frame = |lens: &mut Lens, events| {
            let mut action = None;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 810.))),
                focused: true,
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                action = lens.canvas(
                    ctx,
                    &theme::AppTheme::Night.palette(),
                    &vault,
                    &snap,
                    &[],
                    false,
                );
            });
            (out, action)
        };
        let click = |lens: &mut Lens, title: &str| {
            let _ = frame(lens, vec![]);
            let out = frame(lens, vec![]).0;
            let tree = out.platform_output.accesskit_update.unwrap();
            let target = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.label() == Some(title))
                .filter_map(|(_, n)| n.bounds())
                .max_by(|a, b| a.x0.total_cmp(&b.x0))
                .unwrap_or_else(|| panic!("Missing {title}"));
            let pos = pos2(
                (target.x0 + target.x1) as f32 / 2.,
                (target.y0 + target.y1) as f32 / 2.,
            );
            let pointer = |pressed| {
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]
            };
            let _ = frame(lens, pointer(true));
            frame(lens, pointer(false)).1
        };
        assert!(matches!(
            click(&mut lens, "Starter vault"),
            Some(Action::Preference(Preference::Switch(
                aion_core::VaultMode::Starter
            )))
        ));
        assert!(lens.settings_open());
        assert!(!aion_core::automatic::is_enabled(&vault));
        assert!(matches!(
            click(&mut lens, "Smart Auto-Memory"),
            Some(Action::Preference(Preference::Toast(_, false)))
        ));
        assert!(aion_core::automatic::is_enabled(&vault));
        click(&mut lens, "Smart Auto-Memory");
        assert!(!aion_core::automatic::is_enabled(&vault));
        assert!(matches!(
            click(&mut lens, "Group related notes"),
            Some(Action::Preference(Preference::Grouped(_)))
        ));
        click(&mut lens, "Appearance");
        assert_eq!(lens.hub.page, Page::Appearance);
        assert!(matches!(
            click(&mut lens, "Ocean"),
            Some(Action::Preference(Preference::Palette(
                crate::sculpture::BrainPalette::Ocean
            )))
        ));
        assert!(matches!(
            click(&mut lens, "Plum"),
            Some(Action::Preference(Preference::Theme(theme::AppTheme::Plum)))
        ));
        let _ = frame(
            &mut lens,
            vec![Event::Key {
                key: egui::Key::F,
                pressed: true,
                repeat: false,
                physical_key: None,
                modifiers: egui::Modifiers::CTRL,
            }],
        );
        let _ = frame(&mut lens, vec![Event::Text("linked paths".into())]);
        assert_eq!(lens.hub.page, Page::Graph);
        let before = lens.scene.threads;
        click(&mut lens, "Linked paths");
        assert_ne!(lens.scene.threads, before);
        click(&mut lens, "Clear search");
        click(&mut lens, "Assistants");
        assert!(matches!(
            click(&mut lens, "Connections & handoffs"),
            Some(Action::Navigate(crate::views::AppView::Connect))
        ));
        assert!(!lens.settings_open());
        lens.settings();
        click(&mut lens, "Back to home");
        assert!(lens.wants_paste());
    }
}
