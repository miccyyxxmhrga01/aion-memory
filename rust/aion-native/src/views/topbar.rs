use aion_core::VaultMode;
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText};

use crate::theme::{self, ThemePalette};
use crate::views::AppView;

pub enum TopBarAction {
    SelectView(AppView),
    OpenSearch,
    CopyContext,
    OpenNewMemory,
    OpenSettings,
}

pub fn show_topbar(
    ctx: &egui::Context,
    pal: &ThemePalette,
    active: AppView,
    mode: VaultMode,
    copied_flash: bool,
) -> Option<TopBarAction> {
    let mut action = None;
    if active == AppView::Lens {
        return workspace_bar(ctx, pal, mode);
    }
    let compact = ctx.screen_rect().width() < 1230.;
    egui::TopBottomPanel::top("topbar")
        .show_separator_line(true)
        .exact_height(if compact { 95. } else { 62. })
        .frame(Frame::new().inner_margin(Margin::symmetric(20, 8)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(if compact { 36. } else { 46. });
                let (logo, response) =
                    ui.allocate_exact_size(egui::vec2(32., 32.), egui::Sense::click());
                theme::draw_aion_logo(ui.painter(), logo.center(), 30., pal.accent);
                if response
                    .union(
                        ui.add(
                            egui::Button::new(RichText::new("Aion").size(22.).color(pal.text))
                                .frame(false),
                        ),
                    )
                    .clicked()
                {
                    action = Some(TopBarAction::SelectView(AppView::Home));
                }
                ui.label(RichText::new(mode.label()).size(13.).color(pal.text_muted));
                if !compact {
                    ui.add_space(8.);
                    if let Some(tab) = navigation(ui, active) {
                        action = Some(TopBarAction::SelectView(tab));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 7.;
                    for (label, hint, command) in [
                        (
                            "+ New memory",
                            "Create a memory",
                            TopBarAction::OpenNewMemory,
                        ),
                        ("Settings", "Open settings", TopBarAction::OpenSettings),
                        (
                            if copied_flash {
                                "Copied"
                            } else {
                                "Copy context"
                            },
                            "Review selected notes in Context Lens before copying",
                            TopBarAction::CopyContext,
                        ),
                        (
                            "Search",
                            "Search memories (Ctrl+K)",
                            TopBarAction::OpenSearch,
                        ),
                    ] {
                        let control = match command {
                            TopBarAction::OpenNewMemory => theme::primary(ui, label),
                            TopBarAction::CopyContext => {
                                theme::choice(ui, active == AppView::Lens, label)
                            }
                            _ => ui.button(label),
                        };
                        if control.on_hover_text(hint).clicked() {
                            action = Some(command);
                        }
                    }
                });
            });
            if compact {
                ui.horizontal(|ui| {
                    if let Some(tab) = navigation(ui, active) {
                        action = Some(TopBarAction::SelectView(tab));
                    }
                });
            }
        });
    action
}

fn navigation(ui: &mut egui::Ui, active: AppView) -> Option<AppView> {
    let mut selected = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        ui.spacing_mut().button_padding.x = 9.;
        for (view, label) in [
            (AppView::Home, "Home"),
            (AppView::Explore, "Ask Aion"),
            (AppView::Memories, "Memories"),
            (AppView::Organize, "Organize"),
            (AppView::Sources, "Sources"),
            (AppView::Projects, "Projects"),
            (AppView::Profile, "Profile"),
            (AppView::Connect, "Connect"),
        ] {
            if theme::choice(ui, active == view, label).clicked() {
                selected = Some(view);
            }
        }
    });
    selected
}

/// The map has its own project picker, search and context controls.
fn workspace_bar(ctx: &egui::Context, pal: &ThemePalette, mode: VaultMode) -> Option<TopBarAction> {
    let mut action = None;
    egui::TopBottomPanel::top("workspace_nav")
        .exact_height(58.)
        .show_separator_line(true)
        .frame(
            Frame::new()
                .fill(pal.elevated)
                .inner_margin(Margin::symmetric(18, 10)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 7.;
                let (logo, _) = ui.allocate_exact_size(egui::vec2(27., 30.), egui::Sense::hover());
                theme::draw_aion_logo(ui.painter(), logo.center(), 27., pal.accent);
                ui.label(RichText::new("Aion").size(22.).color(pal.text));
                let full = ui.available_width() > 890.;
                if full {
                    ui.add_space(6.);
                    ui.label(
                        RichText::new(format!("{} vault", mode.label()))
                            .size(13.)
                            .color(pal.text_muted),
                    );
                }
                ui.add_space(if full { 24. } else { 8. });
                let mut destinations = vec![
                    (AppView::Lens, "Universe"),
                    (AppView::Home, "Dashboard"),
                    (AppView::Memories, "Memories"),
                    (AppView::Projects, "Projects"),
                    (AppView::Organize, "Organize"),
                    (AppView::Sources, "Sources"),
                    (AppView::Explore, "Ask Aion"),
                    (AppView::Connect, "Connect"),
                    (AppView::Profile, "Profile"),
                ];
                for (view, label) in destinations.drain(..if full { 4 } else { 3 }) {
                    if theme::choice(ui, view == AppView::Lens, label).clicked() {
                        action = Some(TopBarAction::SelectView(view));
                    }
                }
                ui.menu_button("More", |ui| {
                    ui.set_min_width(145.);
                    for (view, label) in destinations {
                        if ui.button(label).clicked() {
                            action = Some(TopBarAction::SelectView(view));
                            ui.close_menu();
                        }
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::primary(ui, "+ New memory").clicked() {
                        action = Some(TopBarAction::OpenNewMemory);
                    }
                    if ui.button("Settings").clicked() {
                        action = Some(TopBarAction::OpenSettings);
                    }
                    if full
                        && ui
                            .button("Search   Ctrl+K")
                            .on_hover_text("Find memories in the current scope")
                            .clicked()
                    {
                        action = Some(TopBarAction::OpenSearch);
                    }
                });
            });
        });
    action
}
