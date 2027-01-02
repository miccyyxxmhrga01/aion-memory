pub mod connect;
pub mod drawer;
pub mod explore;
pub mod home;
pub mod lens;
pub mod memories;
pub mod modals;
pub mod organize;
pub mod profile;
pub mod projects;
pub mod sources;
pub mod topbar;

use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppView {
    Home,
    Activity,
    Lens,
    Explore,
    Memories,
    Organize,
    Sources,
    Projects,
    Profile,
    Connect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityRange {
    Hours12,
    Hours24,
    Days7,
}

impl ActivityRange {
    pub const ALL: [Self; 3] = [Self::Hours12, Self::Hours24, Self::Days7];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hours12 => "12h",
            Self::Hours24 => "24h",
            Self::Days7 => "7d",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    pub created: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use aion_core::{Vault, VaultMode};
    use eframe::egui::{self, pos2, vec2, Context, RawInput, Rect, Shape};

    fn window(width: f32) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 560.))),
            ..Default::default()
        }
    }

    #[test]
    fn navigation_and_search_fit_at_both_sides_of_breakpoint() {
        let vault = Vault::detect(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vault"),
            None,
        )
        .unwrap();
        let snapshot = vault.snapshot();
        for width in [760., 1149., 1150., 1229., 1230., 1280., 1536.] {
            let ctx = Context::default();
            theme::load_fonts(&ctx);
            theme::apply_theme(&ctx, theme::AppTheme::Night);
            let pal = theme::AppTheme::Night.palette();
            let frame = ctx.run(window(width), |ctx| {
                topbar::show_topbar(ctx, &pal, AppView::Explore, VaultMode::Shared, false);
                explore::show_explore(ctx, &pal, &vault, &snapshot, &mut Default::default());
            });
            let mut found = Vec::new();
            for item in frame.shapes {
                if let Shape::Text(text) = item.shape {
                    let name = text.galley.text();
                    if ["Home", "Settings", "Ask"].contains(&name) {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            item.clip_rect.expand(1.).contains_rect(rect),
                            "{name} clipped at {width}"
                        );
                        assert!(
                            found.iter().all(|r| !rect.intersects(*r)),
                            "{name} overlaps at {width}"
                        );
                        found.push(rect);
                    }
                }
            }
            assert_eq!(found.len(), 3, "missing controls at {width}");
        }
    }

    #[test]
    fn settings_page_is_readable_and_dismisses_with_escape() {
        // Settings must replace the canvas, including its GPU callback.
        let ctx = Context::default();
        let vault = Vault::detect(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vault"),
            None,
        )
        .unwrap();
        let snapshot = vault.snapshot();
        let mut lens = lens::Lens::default();
        lens.settings();
        theme::apply_theme(&ctx, theme::AppTheme::Night);
        let mut draw = |ctx: &Context| {
            lens.canvas(
                ctx,
                &theme::AppTheme::Night.palette(),
                &vault,
                &snapshot,
                &[],
                true,
            );
        };
        let _ = ctx.run(window(760.), &mut draw);
        let frame = ctx.run(window(760.), &mut draw);
        assert!(!frame
            .shapes
            .iter()
            .any(|s| matches!(s.shape, Shape::Callback(_))));
        assert!(frame.shapes.iter().any(|s|matches!(&s.shape,Shape::Rect(r) if r.fill==egui::Color32::BLACK && r.rect.size()==vec2(760.,560.))));
        for label in [
            "General",
            "Appearance",
            "Graph",
            "Keyboard shortcuts",
            "Memories",
            "Projects & universes",
            "Assistants",
            "Activity",
            "Tools & data",
            "Memory vault",
        ] {
            assert!(frame.shapes.iter().any(|item|matches!(&item.shape,Shape::Text(text) if text.galley.text()==label && item.clip_rect.expand(1.).contains_rect(text.galley.rect.translate(text.pos.to_vec2())))),"missing or clipped {label}");
        }
        let mut input = window(760.);
        input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        let _ = ctx.run(input, &mut draw);
        assert!(lens.wants_paste());
    }
}
