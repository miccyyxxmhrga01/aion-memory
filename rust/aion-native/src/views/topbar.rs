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
    let compact = ctx.screen_rect().width() < 1150.;
    egui::TopBottomPanel::top("topbar")
        .show_separator_line(false)
        .exact_height(if compact { 100. } else { 70. })
        .frame(Frame::new().inner_margin(Margin::symmetric(30, 8)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(if compact { 42. } else { 54. });
                let (logo, response) =
                    ui.allocate_exact_size(egui::vec2(32., 32.), egui::Sense::click());
                theme::draw_aion_logo(ui.painter(), logo.center(), 30., pal.accent);
                if response
                    .union(ui.button(RichText::new("Aion").size(21.).color(pal.text)))
                    .clicked()
                {
                    action = Some(TopBarAction::SelectView(AppView::Home));
                }
                ui.label(RichText::new(mode.label()).size(11.5).color(pal.text_muted));
                if !compact {
                    ui.add_space(18.);
                    if let Some(tab) = navigation(ui, pal, active) {
                        action = Some(TopBarAction::SelectView(tab));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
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
                            "Copy the context pack",
                            TopBarAction::CopyContext,
                        ),
                        (
                            "Search",
                            "Search memories (Ctrl+K)",
                            TopBarAction::OpenSearch,
                        ),
                    ] {
                        let color = if matches!(command, TopBarAction::OpenNewMemory) {
                            pal.accent
                        } else {
                            pal.text_secondary
                        };
                        if ui
                            .button(RichText::new(label).size(13.).color(color))
                            .on_hover_text(hint)
                            .clicked()
                        {
                            action = Some(command);
                        }
                    }
                });
            });
            if compact {
                ui.horizontal(|ui| {
                    if let Some(tab) = navigation(ui, pal, active) {
                        action = Some(TopBarAction::SelectView(tab));
                    }
                });
            }
        });
    action
}

fn navigation(ui: &mut egui::Ui, pal: &ThemePalette, active: AppView) -> Option<AppView> {
    let mut selected = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 18.;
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
            let color = if active == view {
                pal.accent
            } else {
                pal.text_secondary
            };
            if ui
                .button(RichText::new(label).size(14.).color(color))
                .clicked()
            {
                selected = Some(view);
            }
        }
    });
    selected
}
