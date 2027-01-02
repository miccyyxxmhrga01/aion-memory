use std::fs;
use std::path::PathBuf;

use eframe::egui::{
    self, vec2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Stroke,
    Ui,
};
use serde::{Deserialize, Serialize};

// Static fallback tokens (Midnight)
pub const CORE_COLOR: Color32 = Color32::from_rgb(105, 235, 238);
pub const SESSION_COLOR: Color32 = Color32::from_rgb(130, 159, 254);
pub const ENTITY_COLOR: Color32 = Color32::from_rgb(213, 149, 252);
pub const AMBER: Color32 = Color32::from_rgb(255, 179, 107);
pub const DANGER: Color32 = Color32::from_rgb(255, 123, 138);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppTheme {
    #[default]
    Night,
    Plum,
    Spruce,
}

impl AppTheme {
    pub const ALL: [Self; 3] = [Self::Night, Self::Plum, Self::Spruce];

    pub fn label(self) -> &'static str {
        match self {
            Self::Night => "Midnight",
            Self::Plum => "Plum",
            Self::Spruce => "Spruce",
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::Night => ThemePalette {
                map_bg: Color32::from_rgb(2, 3, 5),

                elevated: Color32::from_rgb(7, 10, 18),
                surface: Color32::from_rgb(14, 20, 34),
                surface_hover: Color32::from_rgb(24, 34, 54),
                border: Color32::from_rgb(37, 44, 54),
                border_strong: Color32::from_rgb(55, 67, 84),
                text: Color32::from_rgb(240, 244, 255),
                text_secondary: Color32::from_rgb(182, 197, 223),
                text_muted: Color32::from_rgb(147, 158, 181),
                accent: Color32::from_rgb(196, 218, 255),
            },
            Self::Plum => ThemePalette {
                map_bg: Color32::from_rgb(16, 12, 26),

                elevated: Color32::from_rgb(25, 19, 39),
                surface: Color32::from_rgb(33, 24, 49),
                surface_hover: Color32::from_rgb(50, 33, 71),
                border: Color32::from_rgb(72, 55, 93),
                border_strong: Color32::from_rgb(106, 79, 138),
                text: Color32::from_rgb(245, 238, 255),
                text_secondary: Color32::from_rgb(220, 203, 233),
                text_muted: Color32::from_rgb(179, 152, 189),
                accent: Color32::from_rgb(228, 189, 255),
            },
            Self::Spruce => ThemePalette {
                map_bg: Color32::from_rgb(6, 18, 17),

                elevated: Color32::from_rgb(10, 28, 26),
                surface: Color32::from_rgb(13, 35, 33),
                surface_hover: Color32::from_rgb(22, 56, 50),
                border: Color32::from_rgb(35, 76, 67),
                border_strong: Color32::from_rgb(53, 114, 100),
                text: Color32::from_rgb(235, 252, 247),
                text_secondary: Color32::from_rgb(188, 218, 213),
                text_muted: Color32::from_rgb(132, 174, 160),
                accent: Color32::from_rgb(139, 241, 191),
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub map_bg: Color32,

    pub elevated: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TagRule {
    pub field: String, // "contains" | "project" | "tag"
    pub pattern: String,
    pub add_tag: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserPrefs {
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default = "default_brain_palette")]
    pub brain_palette: String,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub grouped: bool,
    #[serde(default)]
    pub tag_rules: Vec<TagRule>,
}

fn default_brain_palette() -> String {
    "spectrum".into()
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            theme: AppTheme::Night,
            brain_palette: default_brain_palette(),
            paused: false,
            reduced_motion: false,
            grouped: false,
            tag_rules: Vec::new(),
        }
    }
}

impl UserPrefs {
    fn path() -> Option<PathBuf> {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|l| PathBuf::from(l).join("Aion").join("native-prefs.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

pub fn load_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_ui".to_owned());
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }
    // Keep Settings typography separate from memory text and the scene labels.
    for (name, path) in [
        ("settings_symbols", r"C:\Windows\Fonts\segmdl2.ttf"),
        ("settings_heading", r"C:\Windows\Fonts\seguisb.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            let mut family = fonts.families[&FontFamily::Proportional].clone();
            family.insert(0, name.into());
            fonts.families.insert(FontFamily::Name(name.into()), family);
        }
    }
    ctx.set_fonts(fonts);
}

#[cfg(windows)]
pub fn system_reduced_motion() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
    }
    let mut animated = 1;
    // SPI_GETCLIENTAREAANIMATION writes one Win32 BOOL and never changes OS preferences.
    unsafe { SystemParametersInfoW(0x1042, 0, &mut animated, 0) != 0 && animated == 0 }
}

#[cfg(not(windows))]
pub fn system_reduced_motion() -> bool {
    false
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let pal = theme.palette();
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.dark_mode = true;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.button_frame = true;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.window_fill = pal.elevated;
    visuals.faint_bg_color = Color32::TRANSPARENT;
    visuals.extreme_bg_color = pal.map_bg;
    visuals.override_text_color = None;
    visuals.selection.bg_fill =
        Color32::from_rgb(pal.accent.r() / 5, pal.accent.g() / 4, pal.accent.b() / 4);
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.window_stroke = Stroke::NONE;
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 12],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 160),
    };

    visuals.widgets.noninteractive.bg_fill = pal.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = pal.surface;
    visuals.widgets.inactive.weak_bg_fill = pal.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = pal.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill =
        Color32::from_rgb(pal.accent.r() / 3, pal.accent.g() / 3, pal.accent.b() / 3);
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.expansion = 0.0;
    for (state, fill, edge) in [
        (&mut visuals.widgets.inactive, 13, 60),
        (&mut visuals.widgets.hovered, 29, 144),
        (&mut visuals.widgets.active, 38, 210),
    ] {
        state.bg_fill = Color32::from_gray(fill);
        state.weak_bg_fill = state.bg_fill;
        state.bg_stroke = Stroke::new(1_f32, Color32::from_gray(edge));
        state.fg_stroke = Stroke::new(1_f32, Color32::from_gray(240));
        state.corner_radius = CornerRadius::same(7);
    }
    visuals.selection.bg_fill = Color32::from_gray(44);
    visuals.selection.stroke = Stroke::new(1_f32, Color32::WHITE);
    style.visuals = visuals;
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.));
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.interact_size.y = 29.0;
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style(style);
}

pub use crate::brand::make_window_icon;

pub fn kind_color(kind: aion_core::Kind) -> Color32 {
    match kind {
        aion_core::Kind::Core => CORE_COLOR,
        aion_core::Kind::Episodic => SESSION_COLOR,
        aion_core::Kind::Entity => ENTITY_COLOR,
    }
}

/// One uninterrupted background under navigation, sidebars and page content.
pub fn star_field(
    painter: &egui::Painter,
    background: egui::Rect,
    pal: &ThemePalette,
    yaw: f32,
    pitch: f32,
) {
    painter.rect_filled(background, 0., pal.map_bg);
    let rgb = |[r, g, b]: [f32; 3], scale: f32| {
        Color32::from_rgb_additive((r * scale) as u8, (g * scale) as u8, (b * scale) as u8)
    };
    for i in 0..710u32 {
        let x = i.wrapping_mul(2654435769) as f32 / u32::MAX as f32;
        let y = (i + 71).wrapping_mul(2246822519).rotate_left(9) as f32 / u32::MAX as f32;
        let pos = background.min
            + background.size()
                * egui::vec2(
                    (x + yaw * 0.017).rem_euclid(1.),
                    (y + pitch * 0.025).rem_euclid(1.),
                );
        painter.circle_filled(
            pos,
            0.48 + 0.095 * (i % 5) as f32,
            rgb([0.64, 0.8, 1.], 29. + (i % 60) as f32),
        );
    }
}

pub fn choice(
    ui: &mut egui::Ui,
    selected: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let accent = ui.visuals().selection.stroke.color;
    let label = if selected {
        text.into().color(accent)
    } else {
        text.into()
    };
    let response = ui.add(
        egui::Button::new(label)
            .selected(selected)
            .corner_radius(6.),
    );
    focus_ring(ui, &response);
    response
}

pub fn focus_ring(ui: &egui::Ui, response: &egui::Response) {
    if response.has_focus() && response.enabled() {
        ui.painter().rect_stroke(
            response.rect.expand(2.),
            7.,
            Stroke::new(1.5_f32, ui.visuals().selection.stroke.color),
            egui::StrokeKind::Outside,
        );
    }
}

pub fn primary(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let response = ui.add(
        egui::Button::new(text.into().color(Color32::WHITE))
            .stroke(Stroke::new(1_f32, Color32::from_gray(125)))
            .min_size(egui::vec2(0., 32.)),
    );
    focus_ring(ui, &response);
    response
}

pub fn clipped(ui: &Ui, pos: Pos2, width: f32, text: &str, size: f32, color: Color32) {
    let job =
        egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
    let mut job = job;
    job.wrap.max_width = width.max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter()
        .galley(pos - vec2(0., galley.size().y / 2.), galley, color);
}
