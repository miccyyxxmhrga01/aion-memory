use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};
use serde::{Deserialize, Serialize};

// Static fallback tokens (Midnight)
pub const CORE_COLOR: Color32 = Color32::from_rgb(105, 235, 238);
pub const SESSION_COLOR: Color32 = Color32::from_rgb(130, 159, 254);
pub const ENTITY_COLOR: Color32 = Color32::from_rgb(213, 149, 252);
pub const AMBER: Color32 = Color32::from_rgb(255, 179, 107);
pub const DANGER: Color32 = Color32::from_rgb(255, 123, 138);
pub const TEXT: Color32 = Color32::from_rgb(238, 244, 255);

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
                map_bg: Color32::from_rgb(4, 9, 16),

                elevated: Color32::from_rgb(10, 16, 29),
                surface: Color32::from_rgb(13, 20, 34),
                surface_hover: Color32::from_rgb(19, 30, 50),
                border: Color32::from_rgb(37, 44, 54),
                border_strong: Color32::from_rgb(55, 67, 84),
                text: Color32::from_rgb(238, 244, 255),
                text_secondary: Color32::from_rgb(182, 197, 223),
                text_muted: Color32::from_rgb(122, 139, 168),
                accent: Color32::from_rgb(103, 238, 245),

                map_glow_rgb: [0.035, 0.085, 0.14],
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

                map_glow_rgb: [0.24, 0.10, 0.27],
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

                map_glow_rgb: [0.055, 0.24, 0.20],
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

    pub map_glow_rgb: [f32; 3],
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
    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    let pal = theme.palette();
    let mut style = (*ctx.style()).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.dark_mode = true;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.button_frame = false;
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.window_fill = pal.elevated;
    visuals.faint_bg_color = Color32::TRANSPARENT;
    visuals.extreme_bg_color = pal.map_bg;
    visuals.override_text_color = None;
    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 56);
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
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = pal.surface;
    visuals.widgets.inactive.weak_bg_fill = pal.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = pal.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = pal.surface_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill =
        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 38);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(14.0, 10.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style(style);
}

/// Draw Aion's orbital "A" brand mark using crisp vector strokes.
pub fn draw_aion_logo(painter: &egui::Painter, center: egui::Pos2, size: f32, accent: Color32) {
    let r = size * 0.48;
    painter.circle_filled(
        center,
        r * 1.15,
        Color32::from_rgba_unmultiplied(114, 159, 255, 28),
    );
    painter.circle_stroke(
        center,
        r * 0.88,
        Stroke::new(size * 0.06, Color32::from_rgb(122, 165, 255)),
    );
    let top = egui::pos2(center.x, center.y - r * 0.62);
    let left = egui::pos2(center.x - r * 0.48, center.y + r * 0.56);
    let right = egui::pos2(center.x + r * 0.48, center.y + r * 0.56);
    painter.line_segment([left, top], Stroke::new(size * 0.095, accent));
    painter.line_segment(
        [top, right],
        Stroke::new(size * 0.095, Color32::from_rgb(199, 146, 255)),
    );
    painter.line_segment(
        [
            egui::pos2(center.x - r * 0.25, center.y + r * 0.14),
            egui::pos2(center.x + r * 0.25, center.y + r * 0.14),
        ],
        Stroke::new(size * 0.075, TEXT),
    );
    painter.circle_filled(top, size * 0.08, Color32::WHITE);
}

pub fn kind_color(kind: aion_core::Kind) -> Color32 {
    match kind {
        aion_core::Kind::Core => CORE_COLOR,
        aion_core::Kind::Episodic => SESSION_COLOR,
        aion_core::Kind::Entity => ENTITY_COLOR,
    }
}

/// Generate a crisp 64x64 RGBA orbital-A icon for the Windows titlebar & taskbar.
pub fn make_window_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    let put = |buf: &mut [u8], x: u32, y: u32, r: f32, g: f32, b: f32, a: f32| {
        if x >= size || y >= size || a <= 0.0 {
            return;
        }
        let idx = ((y * size + x) * 4) as usize;
        let aa = a.clamp(0.0, 1.0);
        let inv = 1.0 - aa;
        buf[idx] = (r * 255.0 * aa + buf[idx] as f32 * inv) as u8;
        buf[idx + 1] = (g * 255.0 * aa + buf[idx + 1] as f32 * inv) as u8;
        buf[idx + 2] = (b * 255.0 * aa + buf[idx + 2] as f32 * inv) as u8;
        buf[idx + 3] = ((aa + (buf[idx + 3] as f32 / 255.0) * inv) * 255.0).min(255.0) as u8;
    };
    let dist_to_seg = |px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32| -> f32 {
        let vx = x1 - x0;
        let vy = y1 - y0;
        let wx = px - x0;
        let wy = py - y0;
        let len2 = (vx * vx + vy * vy).max(1e-5);
        let t = ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0);
        let dx = px - (x0 + t * vx);
        let dy = py - (y0 + t * vy);
        (dx * dx + dy * dy).sqrt()
    };

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let r = ((px - c).powi(2) + (py - c).powi(2)).sqrt();
            if r < 29.0 {
                let edge = ((29.0 - r) / 1.5).clamp(0.0, 1.0);
                put(&mut rgba, x, y, 0.035, 0.055, 0.105, edge);
            }
            let ring_d = (r - 24.5).abs();
            if ring_d < 2.2 {
                let a = (1.0 - ring_d / 2.2).clamp(0.0, 1.0) * 0.9;
                put(&mut rgba, x, y, 0.48, 0.65, 1.0, a);
            }
            let d_left = dist_to_seg(px, py, 20.0, 44.0, 32.0, 16.0);
            if d_left < 3.1 {
                let a = ((3.1 - d_left) / 1.1).clamp(0.0, 1.0);
                put(&mut rgba, x, y, 0.40, 0.93, 0.96, a);
            }
            let d_right = dist_to_seg(px, py, 32.0, 16.0, 44.0, 44.0);
            if d_right < 3.1 {
                let a = ((3.1 - d_right) / 1.1).clamp(0.0, 1.0);
                put(&mut rgba, x, y, 0.78, 0.57, 1.0, a);
            }
            let d_bar = dist_to_seg(px, py, 25.5, 34.5, 38.5, 34.5);
            if d_bar < 2.5 {
                let a = ((2.5 - d_bar) / 1.0).clamp(0.0, 1.0);
                put(&mut rgba, x, y, 0.94, 0.96, 1.0, a);
            }
            let d_top = ((px - 32.0).powi(2) + (py - 16.0).powi(2)).sqrt();
            if d_top < 3.2 {
                let a = ((3.2 - d_top) / 1.1).clamp(0.0, 1.0);
                put(&mut rgba, x, y, 1.0, 1.0, 1.0, a);
            }
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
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
    let mut mesh = egui::Mesh::default();
    let pivot = background.center() - egui::vec2(0., background.height() * 0.2);
    mesh.colored_vertex(pivot, rgb(pal.map_glow_rgb, 144.));
    for i in 0..=64 {
        let a = i as f32 * std::f32::consts::TAU / 64.;
        mesh.colored_vertex(
            pivot
                + egui::vec2(
                    a.cos() * background.width() * 0.76,
                    a.sin() * background.height() * 0.94,
                ),
            Color32::TRANSPARENT,
        );
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    painter.add(mesh);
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
    let text = text.into();
    let label = if selected {
        text.color(ui.visuals().selection.stroke.color).strong()
    } else {
        text
    };
    ui.add(egui::Button::new(label).frame(false))
}
