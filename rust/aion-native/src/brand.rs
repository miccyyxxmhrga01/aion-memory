//! Native Aion mark. Windows packaging uses the same vector outlines.
mod mark;

use eframe::egui;

pub fn draw_aion_logo(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    _accent: egui::Color32,
) {
    // Keep one brand color across all interface palettes.
    let [r, g, b] = mark::ICE;
    let ink = egui::Color32::from_rgb(r, g, b);
    for outline in mark::OUTLINES {
        let points = outline
            .iter()
            .map(|&(x, y)| center + egui::vec2(x - 32., y - 32.) * (size / 64.))
            .collect();
        painter.add(egui::Shape::convex_polygon(points, ink, egui::Stroke::NONE));
    }
}

pub fn make_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: mark::icon(64),
        width: 64,
        height: 64,
    }
}
