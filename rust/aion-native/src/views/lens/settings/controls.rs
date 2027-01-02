use super::*;
use egui::{Align2, FontId, Response, Sense, Stroke, StrokeKind, WidgetInfo, WidgetType};

pub(super) const INK: Color32 = Color32::from_rgb(244, 244, 246);
pub(super) const MUTED: Color32 = Color32::from_rgb(168, 168, 178);
pub(super) const EDGE: Color32 = Color32::from_rgb(39, 39, 44);
pub(super) const BLUE: Color32 = Color32::from_rgb(54, 126, 244);
pub(super) const HOVER: Color32 = Color32::from_rgb(34, 34, 38);

fn focus(ui: &Ui, r: &Response, radius: u8) {
    if r.has_focus() {
        ui.painter().rect_stroke(
            r.rect.expand(1.),
            radius,
            Stroke::new(1.5_f32, BLUE),
            StrokeKind::Inside,
        );
    }
}

fn settings_font(ui: &Ui, name: &'static str, size: f32) -> FontId {
    let family = egui::FontFamily::Name(name.into());
    if ui.fonts(|f| f.families().contains(&family)) {
        FontId::new(size, family)
    } else {
        FontId::proportional(size)
    }
}

pub(super) fn title_font(ui: &Ui, size: f32) -> FontId {
    settings_font(ui, "settings_heading", size)
}

pub(super) fn icon(ui: &Ui, at: egui::Pos2, glyph: &str, size: f32, color: Color32) {
    // A small outlined folder reads more clearly than the Windows document glyph.
    if glyph == "\u{e8b7}" {
        let path = [
            (-8., -6.),
            (-2., -6.),
            (0., -4.),
            (8., -4.),
            (8., 6.),
            (-8., 6.),
        ];
        ui.painter().add(egui::Shape::closed_line(
            path.map(|(x, y)| at + vec2(x, y) * (size / 18.)).to_vec(),
            Stroke::new(1.25_f32, color),
        ));
        return;
    }
    ui.painter().text(
        at,
        Align2::CENTER_CENTER,
        glyph,
        settings_font(ui, "settings_symbols", size),
        color,
    );
}

pub(super) fn nav(ui: &mut Ui, page: Page, selected: bool, height: f32) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    r.widget_info(|| {
        WidgetInfo::selected(WidgetType::RadioButton, r.enabled(), selected, page.title())
    });
    if selected || r.hovered() {
        ui.painter().rect_filled(
            rect,
            9,
            if selected {
                Color32::from_rgb(49, 49, 54)
            } else {
                HOVER
            },
        );
    }
    focus(ui, &r, 9);
    let ink = if selected {
        Color32::WHITE
    } else {
        Color32::from_gray(224)
    };
    icon(
        ui,
        rect.left_center() + vec2(20., 0.),
        page.glyph(),
        16.,
        ink,
    );
    ui.painter().text(
        rect.left_center() + vec2(39., -1.),
        Align2::LEFT_CENTER,
        page.title(),
        FontId::proportional(if rect.width() < 215. { 15. } else { 17. }),
        ink,
    );
    r.clicked()
}

pub(super) fn close(ui: &mut Ui, rect: Rect, label: &str) -> bool {
    let r = ui.interact(rect, ui.id().with(label), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, r.enabled(), label));
    let c = rect.center();
    ui.painter().circle_filled(
        c,
        rect.width() / 2.,
        if r.hovered() {
            Color32::from_gray(55)
        } else {
            HOVER
        },
    );
    for y in [-1., 1.] {
        let v = vec2(1., y) * rect.width() * 0.15;
        ui.painter()
            .line_segment([c - v, c + v], Stroke::new(1.45_f32, INK));
    }
    focus(ui, &r, 20);
    r.on_hover_text(label).clicked()
}

pub(super) fn heading(ui: &mut Ui, title: &str) {
    ui.add_space(if ui.ctx().screen_rect().height() < 735. {
        14.
    } else {
        22.
    });
    ui.label(
        RichText::new(title)
            .font(title_font(ui, 17.))
            .strong()
            .color(INK),
    );
    ui.add_space(6.);
}

pub(super) fn group(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .stroke(Stroke::new(1_f32, EDGE))
        .corner_radius(16)
        .inner_margin(Margin::symmetric(16, 1))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            body(ui);
        });
}

pub(super) fn line(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1_f32, EDGE));
}

pub(super) fn row(ui: &mut Ui, title: &str, hint: &str, controls: f32, body: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.add_space(12.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.;
        ui.allocate_ui_with_layout(
            vec2((width - controls - 12.).max(60.), 24.),
            Layout::top_down(Align::Min),
            |ui| {
                ui.label(RichText::new(title).size(16.5).color(INK));
                if !hint.is_empty() {
                    ui.add_space(2.);
                    ui.add(egui::Label::new(RichText::new(hint).size(14.5).color(MUTED)).wrap());
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), body);
    });
    ui.add_space(12.);
}

pub(super) fn toggle(ui: &mut Ui, title: &str, hint: &str, value: bool) -> bool {
    let mut changed = false;
    row(ui, title, hint, 56., |ui| {
        let (area, mut r) = ui.allocate_exact_size(vec2(50., 36.), Sense::click());
        changed = r.clicked();
        if changed {
            r.mark_changed();
        }
        r.widget_info(|| {
            WidgetInfo::selected(WidgetType::Checkbox, r.enabled(), value ^ changed, title)
        });
        let on = value ^ changed;
        let track = Rect::from_center_size(area.center(), vec2(50., 28.));
        let bg = match (on, r.hovered()) {
            (true, true) => Color32::from_rgb(74, 144, 255),
            (true, false) => Color32::from_rgb(43, 112, 226),
            (false, true) => Color32::from_gray(73),
            (false, false) => Color32::from_rgb(47, 47, 52),
        };
        ui.painter().rect_filled(track, 14, bg);
        ui.painter().circle_filled(
            track.center() + vec2(if on { 11. } else { -11. }, 0.),
            10.,
            Color32::WHITE,
        );
        focus(ui, &r, 17);
    });
    changed
}

pub(super) fn card(
    ui: &mut Ui,
    width: f32,
    label: &str,
    hint: &str,
    glyph: &str,
    selected: bool,
) -> bool {
    let font = FontId::proportional(14.5);
    let text = ui
        .painter()
        .layout(hint.to_owned(), font, MUTED, width - 32.);
    let (rect, r) =
        ui.allocate_exact_size(vec2(width, 87. + text.size().y.max(40.)), Sense::click());
    r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, r.enabled(), selected, label));
    let fill = if selected {
        Color32::from_rgb(8, 16, 32)
    } else if r.hovered() {
        Color32::from_gray(18)
    } else {
        Color32::BLACK
    };
    let border = if selected {
        Stroke::new(1.5_f32, BLUE)
    } else {
        Stroke::new(1_f32, EDGE)
    };
    ui.painter()
        .rect(rect, 15, fill, border, StrokeKind::Inside);
    focus(ui, &r, 15);
    icon(ui, rect.min + vec2(27., 26.), glyph, 19., INK);
    ui.painter().text(
        rect.min + vec2(16., 46.),
        Align2::LEFT_TOP,
        label,
        title_font(ui, 17.5),
        INK,
    );
    ui.painter().galley(rect.min + vec2(16., 71.), text, MUTED);
    r.clicked()
}

pub(super) fn command(ui: &mut Ui, name: &str, hint: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 53.), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, r.enabled(), name));
    if r.hovered() {
        ui.painter()
            .rect_filled(rect.shrink2(vec2(0., 4.)).expand2(vec2(8., 0.)), 9, HOVER);
    }
    focus(ui, &r, 8);
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(16.5),
        INK,
    );
    ui.painter().text(
        rect.right_center() - vec2(28., 0.),
        Align2::RIGHT_CENTER,
        hint,
        FontId::proportional(14.),
        MUTED,
    );
    icon(
        ui,
        rect.right_center() - vec2(8., 0.),
        "\u{e76c}",
        13.,
        MUTED,
    );
    r.clicked()
}

pub(super) fn pill(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let button = egui::Button::new(RichText::new(label).size(14.5).color(INK))
        .stroke(Stroke::new(1_f32, if selected { BLUE } else { EDGE }))
        .fill(if selected {
            Color32::from_rgb(18, 36, 65)
        } else {
            Color32::from_gray(20)
        })
        .min_size(vec2(60., 32.))
        .corner_radius(16);
    let r = ui.add(button);
    r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, r.enabled(), selected, label));
    focus(ui, &r, 16);
    r.clicked()
}
