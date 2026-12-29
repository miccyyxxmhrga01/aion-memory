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
