//! Native Aion mark. Windows packaging uses the same vector outlines.
mod mark;

use eframe::egui;

pub fn make_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: mark::icon(64),
        width: 64,
        height: 64,
    }
}
