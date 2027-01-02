use crate::theme::ThemePalette;
use crate::views::AppView;
use aion_core::VaultMode;
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText};

pub enum TopBarAction {
    Home,
    OpenSettings,
    OpenNewMemory,
}

pub fn show_topbar(
    ctx: &egui::Context,
    pal: &ThemePalette,
    active: AppView,
    mode: VaultMode,
    _copied: bool,
) -> Option<TopBarAction> {
    let mut action = None;
    egui::TopBottomPanel::top("return_to_graph")
        .exact_height(52.)
        .frame(Frame::new().inner_margin(Margin::symmetric(18, 9)))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                if ui.button("Home").clicked() {
                    action = Some(TopBarAction::Home);
                }
                ui.label(
                    RichText::new(format!("{} vault", mode.label()))
                        .color(pal.text_muted)
                        .size(13.),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Settings").clicked() {
                        action = Some(TopBarAction::OpenSettings);
                    }
                    if active == AppView::Memories && ui.button("+ New memory").clicked() {
                        action = Some(TopBarAction::OpenNewMemory);
                    }
                });
            });
        });
    action
}
