mod dashboard;
use std::collections::BTreeSet;
use std::sync::Arc;

use aion_core::{Kind, VaultSnapshot};
use chrono::{DateTime, Duration, Local, TimeZone};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::cortex_wgpu;
use crate::sculpture::{CortexState, PlacedNode, Vec2 as SVec2};
use crate::theme::{self, ThemePalette};
use crate::views::ActivityRange;

pub enum HomeAction {
    OpenNote(String),
    OpenSource(String),
    OpenExplore,
    Project(String),
    OpenNewMemory,
    OpenTools,
    ToggleGrouping,
    Browse { kind: Option<Kind>, assistant: Option<String> },
}

#[allow(clippy::too_many_arguments)]
pub fn show_home(
    ctx: &egui::Context,
    pal: &ThemePalette,
    snap: &VaultSnapshot,
    placed: &Arc<Vec<PlacedNode>>,
    cortex: &mut CortexState,
    range: &mut ActivityRange,
    hovered_bin: &mut Option<usize>,
    last_drag_pos: &mut Option<egui::Pos2>,
    modal_open: bool,
) -> Option<HomeAction> {
    let mut action = None;

    // Main full-bleed 3D GPU brain viewport
    egui::CentralPanel::default()
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let screen = ui.available_rect_before_wrap();
            let dashboard = dashboard::Dashboard::new(screen);
            let rect = dashboard.map;
            let resp = ui.allocate_rect(rect, Sense::click_and_drag());
            let center = rect.center();

            if let Some(target_path) = cortex.focus_path.take() {
                if let Some((idx, node)) = placed
                    .iter()
                    .enumerate()
                    .find(|(_, n)| n.path == target_path)
                {
                    let proj = cortex.projector(rect.width(), rect.height());
                    let sp = proj.project(node.tip);
                    cortex.zoom = cortex.zoom.max(2.2);
                    cortex.pan.x -= sp.x * (cortex.zoom / proj.zoom);
                    cortex.pan.y -= sp.y * (cortex.zoom / proj.zoom);
                    cortex.hovered_node = Some(idx);
                    cortex.highlighted_paths.clear();
                    cortex.highlighted_paths.insert(target_path);
                }
            }

            let proj = cortex.projector(rect.width(), rect.height());

            // Hit-test memory dots & source diamonds
            let pointer_pos = ui.input(|i| i.pointer.hover_pos());
            if !modal_open && cortex.held_node.is_none() && !cortex.dragging_bg {
                let mut found = None;
                if let Some(pp) = pointer_pos {
                    if rect.contains(pp) {
                        let mut best_d = 15.0_f32 * 15.0_f32;
                        for (idx, node) in placed.iter().enumerate() {
                            let sp = proj.project(node.tip);
                            let sx = center.x + sp.x;
                            let sy = center.y + sp.y;
                            let dx = pp.x - sx;
                            let dy = pp.y - sy;
                            let d2 = dx * dx + dy * dy;
                            if d2 < best_d {
                                best_d = d2;
                                found = Some(idx);
                            }
                        }
                    }
                }
                cortex.hovered_node = found;
            }

            // Keyboard arrow rotation & +/-/0 zoom
            if !modal_open && !ctx.wants_keyboard_input() {
                ui.input(|i| {
                    if i.key_pressed(egui::Key::ArrowLeft) {
                        if cortex.zoom > 1.01 {
                            cortex.pan.x += 40.0;
                        } else {
                            cortex.yaw -= 0.16;
                        }
                    }
                    if i.key_pressed(egui::Key::ArrowRight) {
                        if cortex.zoom > 1.01 {
                            cortex.pan.x -= 40.0;
                        } else {
                            cortex.yaw += 0.16;
                        }
                    }
                    if i.key_pressed(egui::Key::ArrowUp) {
                        if cortex.zoom > 1.01 {
                            cortex.pan.y += 40.0;
                        } else {
                            cortex.pitch = (cortex.pitch - 0.12).clamp(-1.30, 1.30);
                        }
                    }
                    if i.key_pressed(egui::Key::ArrowDown) {
                        if cortex.zoom > 1.01 {
                            cortex.pan.y -= 40.0;
                        } else {
                            cortex.pitch = (cortex.pitch + 0.12).clamp(-1.30, 1.30);
                        }
                    }
                    if i.key_pressed(egui::Key::Home) || i.key_pressed(egui::Key::Num0) {
                        cortex.reset();
                        cortex.highlighted_paths.clear();
                    }
                    if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                        cortex.zoom = (cortex.zoom * 1.25).clamp(1.0, 4.0);
                    }
                    if i.key_pressed(egui::Key::Minus) {
                        cortex.zoom = (cortex.zoom * 0.8).clamp(1.0, 4.0);
                        if cortex.zoom <= 1.01 {
                            cortex.pan = SVec2::ZERO;
                        }
                    }
                });
            }

            if !modal_open && resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.5 {
                    let factor = (1.0 + scroll * 0.002).clamp(0.8, 1.25);
                    cortex.zoom = (cortex.zoom * factor).clamp(0.75, 4.0);
                    if (cortex.zoom - 1.0).abs() <= 0.02 {
                        cortex.pan = SVec2::ZERO;
                    }
                }
            }

            if !modal_open {
                // Retain the press and release even when a short drag fits in one frame.
                let mut release = None;
                ui.input(|input| {
                    for event in &input.events {
                        if let egui::Event::PointerButton {pos, button, pressed, ..} = *event {
                            if pressed {
                                *last_drag_pos = (rect.contains(pos) && resp.contains_pointer()).then_some(pos);
                            } else {
                                release = Some((pos, button));
                            }
                        }
                    }
                });
                let right_drag = resp.dragged_by(egui::PointerButton::Secondary)
                    || matches!(release, Some((_, egui::PointerButton::Secondary)));
                let shift_held = ui.input(|i| i.modifiers.shift);
                if resp.drag_started() {
                    if !right_drag && !shift_held {
                        if let Some(hi) = cortex.hovered_node {
                            cortex.held_node = Some(hi);
                            cortex.drag_origin = placed[hi].tip;
                            cortex.pull = cortex.body;
                            cortex.pull_vel = SVec2::ZERO;
                        } else {
                            cortex.dragging_bg = true;
                        }
                    } else {
                        cortex.dragging_bg = true;
                    }
                    cortex.spin = 0.0;
                }
                let current = release.map(|r| r.0).or(pointer_pos);
                let delta = current.zip(*last_drag_pos).map_or(Vec2::ZERO, |(now,prev)|now-prev);
                if (resp.dragged() || (release.is_some() && (cortex.dragging_bg || cortex.held_node.is_some() || delta.length_sq()>36.)))
                    && delta != Vec2::ZERO {
                    *last_drag_pos = current;
                    if cortex.held_node.is_some() {
                        cortex.pull.x += delta.x / cortex.zoom;
                        cortex.pull.y += delta.y / cortex.zoom;
                    } else if right_drag || shift_held || cortex.zoom > 1.01 {
                        cortex.pan.x += delta.x;
                        cortex.pan.y += delta.y;
                    } else {
                        let size = rect.width().min(rect.height()).max(200.0);
                        let angle = (delta.x * std::f32::consts::TAU) / size;
                        cortex.yaw += angle;
                        cortex.pitch = (cortex.pitch + (delta.y * 3.2) / rect.height().max(200.0))
                            .clamp(-1.30, 1.30);
                        cortex.lag.x = (cortex.lag.x - angle * 83.0).clamp(-95.0, 95.0);
                        cortex.lag.y =
                            (cortex.lag.y - (delta.y / proj.unit) * 0.56).clamp(-58.0, 58.0);
                        cortex.spin = (angle * 38.0).clamp(-3.5, 3.5);
                    }
                }
                if resp.drag_stopped() || release.is_some() {
                    cortex.held_node = None;
                    cortex.dragging_bg = false;
                    *last_drag_pos = None;
                }
                if resp.double_clicked() && cortex.hovered_node.is_none() {
                    cortex.reset();
                } else if resp.clicked() {
                    if let Some(hi) = cortex.hovered_node {
                        if let Some(node) = placed.get(hi) {
                            if node.is_source {
                                if let Some(sid) = node.path.strip_prefix("source:") {
                                    action = Some(HomeAction::OpenSource(sid.to_string()));
                                }
                            } else {
                                action = Some(HomeAction::OpenNote(node.path.clone()));
                            }
                        }
                    }
                }
                if cortex.hovered_node.is_some() {
                    ctx.set_cursor_icon(if cortex.held_node.is_some() {
                        egui::CursorIcon::Grabbing
                    } else {
                        egui::CursorIcon::PointingHand
                    });
                } else if cortex.dragging_bg {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }
            }

            let mut active_threads = BTreeSet::new();
            if let Some(held) = cortex.held_node.and_then(|i| placed.get(i)) {
                active_threads.insert(held.thread_idx);
            }
            let mut active_neighbors = BTreeSet::new();
            if let Some(hi) = cortex.hovered_node {
                if let Some(src) = placed.get(hi) {
                    active_neighbors.insert(hi);
                    for (idx, other) in placed.iter().enumerate() {
                        if src.links.iter().any(|l| l == &other.path)
                            || other.links.iter().any(|l| l == &src.path)
                        {
                            active_neighbors.insert(idx);
                        }
                    }
                }
            }
            for (idx, node) in placed.iter().enumerate() {
                if cortex.highlighted_paths.contains(&node.path) {
                    active_threads.insert(node.thread_idx);
                    active_neighbors.insert(idx);
                }
            }

            cortex_wgpu::draw(ui, rect, cortex, placed, &active_threads,
                &active_neighbors);

            // Top-left orbital A logo + wordmark overlay
            let brand_pos = egui::pos2(dashboard.recent.left() + 16.0, screen.top() + 35.0);
            theme::draw_aion_logo(ui.painter(), brand_pos, 32.0, pal.accent);
            ui.painter().text(
                egui::pos2(brand_pos.x + 26.0, brand_pos.y),
                Align2::LEFT_CENTER,
                "Aion",
                FontId::proportional(23.0),
                pal.text,
            );

            // Hover tooltip pill tinted to dot's palette color (matching dashboard.css)
            if let Some(hi) = cortex.hovered_node {
                if let Some(node) = placed.get(hi) {
                    let sp = proj.project(node.tip);
                    let pos = egui::pos2(center.x + sp.x, center.y + sp.y - 26.0);
                    let base_rgb = cortex.palette.colors()[node.color_idx % 8];
                    let node_col = Color32::from_rgb(
                        (base_rgb[0] * 255.0) as u8,
                        (base_rgb[1] * 255.0) as u8,
                        (base_rgb[2] * 255.0) as u8,
                    );
                    let label = if node.is_source {
                        format!("Original · {}", node.title)
                    } else {
                        match &node.cluster_label {
                            Some(cl) => format!("{}  ·  {}", node.title, cl),
                            None => node.title.clone(),
                        }
                    };
                    let galley = ui.painter().layout_no_wrap(
                        label,
                        FontId::proportional(13.0),
                        pal.text,
                    );
                    let pad = egui::vec2(12.0, 6.0);
                    let pill = Rect::from_center_size(pos, galley.size() + pad * 2.0);
                    ui.painter().rect_filled(
                        pill,
                        CornerRadius::same(10),
                        Color32::from_rgba_unmultiplied(12, 22, 38, 240),
                    );
                    ui.painter().rect_stroke(
                        pill,
                        CornerRadius::same(10),
                        Stroke::new(1.1_f32, node_col),
                        StrokeKind::Inside,
                    );
                    ui.painter().galley(pill.min + pad, galley, pal.text);
                }
            }

            dashboard.draw(ui, pal, snap, range, hovered_bin, &mut action);

            // Bottom-right subtle map controls matching Cortex3D.tsx ([Group]  −  ⛶  +)
            let controls_rect = Rect::from_min_size(
                egui::pos2(dashboard.assistants.right() - 164.0, dashboard.assistants.bottom() + 10.0),
                Vec2::new(162.0, 28.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(controls_rect), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let group_col = if cortex.grouped {
                        pal.accent
                    } else {
                        pal.text_secondary
                    };
                    if ui
                        .add_sized(
                            [54.0, 26.0],
                            egui::Button::new(RichText::new("Group").size(11.5).color(group_col))
                                .fill(if cortex.grouped {
                                    Color32::from_rgba_unmultiplied(
                                        pal.accent.r(),
                                        pal.accent.g(),
                                        pal.accent.b(),
                                        32,
                                    )
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Group related notes")
                        .clicked()
                    {
                        cortex.grouped = !cortex.grouped;
                        action = Some(HomeAction::ToggleGrouping);
                    }
                    if ui
                        .add_sized(
                            [28.0, 26.0],
                            egui::Button::new(
                                RichText::new("−").size(15.0).color(pal.text_secondary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Zoom out (−)")
                        .clicked()
                    {
                        cortex.zoom = (cortex.zoom * 0.8).clamp(1.0, 4.0);
                        if cortex.zoom <= 1.01 {
                            cortex.pan = SVec2::ZERO;
                        }
                    }
                    if ui
                        .add_sized(
                            [28.0, 26.0],
                            egui::Button::new(
                                RichText::new("⛶").size(14.0).color(pal.text_secondary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Reset map (Home)")
                        .clicked()
                    {
                        cortex.reset();
                        cortex.highlighted_paths.clear();
                    }
                    if ui
                        .add_sized(
                            [28.0, 26.0],
                            egui::Button::new(
                                RichText::new("+").size(15.0).color(pal.text_secondary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        )
                        .on_hover_text("Zoom in (+)")
                        .clicked()
                    {
                        cortex.zoom = (cortex.zoom * 1.25).clamp(1.0, 4.0);
                    }
                });
            });
        });

    action
}

fn draw_activity_chart(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    snap: &VaultSnapshot,
    width: f32,
    range: &mut ActivityRange,
    hovered_bin: &mut Option<usize>,
) {
    let now = Local::now();
    let (count, daily) = match *range {
        ActivityRange::Hours12 => (12usize, false),
        ActivityRange::Hours24 => (24usize, false),
        ActivityRange::Days7 => (7usize, true),
    };
    let end_naive = if daily {
        now.date_naive().and_hms_opt(0, 0, 0).unwrap()
    } else {
        let t = now.time();
        now.date_naive()
            .and_hms_opt(chrono::Timelike::hour(&t), 0, 0)
            .unwrap()
    };
    let end: DateTime<Local> = Local
        .from_local_datetime(&end_naive)
        .single()
        .unwrap_or(now);

    let mut bins: Vec<(i64, String, usize)> = Vec::with_capacity(count);
    for i in 0..count {
        let offset = (count - 1 - i) as i64;
        let dt = if daily {
            end - Duration::days(offset)
        } else {
            end - Duration::hours(offset)
        };
        let label = if daily {
            dt.format("%b %d").to_string()
        } else {
            dt.format("%H:00").to_string()
        };
        bins.push((dt.timestamp_millis(), label, 0));
    }

    for note in &snap.summaries {
        for b in bins.iter_mut().rev() {
            if note.mtime_ms >= b.0 {
                b.2 += 1;
                break;
            }
        }
    }

    ui.horizontal(|ui| {
        let title = if let Some(idx) = *hovered_bin {
            if let Some((_, lbl, cnt)) = bins.get(idx) {
                format!(
                    "{lbl} · {cnt} {}",
                    if *cnt == 1 { "note" } else { "notes" }
                )
            } else {
                "Activity".into()
            }
        } else {
            "Activity".into()
        };
        ui.label(RichText::new(title).size(14.0).strong().color(pal.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for r in ActivityRange::ALL.into_iter().rev() {
                let selected = *range == r;
                let btn = ui.add(
                    egui::Button::new(RichText::new(r.label()).size(11.0).color(if selected {
                        pal.accent
                    } else {
                        pal.text_muted
                    }))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(6)),
                );
                if btn.clicked() {
                    *range = r;
                    *hovered_bin = None;
                }
            }
        });
    });

    let plot_h = (ui.available_height()-20.).max(24.);
    let (plot_rect, plot_resp) =
        ui.allocate_exact_size(Vec2::new(width, plot_h), Sense::hover());
    if let Some(pos) = plot_resp.hover_pos() {
        let rel_x = ((pos.x - plot_rect.left()) / plot_rect.width().max(1.0)).clamp(0.0, 1.0);
        *hovered_bin = Some((rel_x * (count - 1) as f32).round() as usize);
    } else {
        *hovered_bin = None;
    }

    let painter = ui.painter_at(plot_rect);
    let peak = bins.iter().map(|b| b.2).max().unwrap_or(1).max(1) as f32;
    let pts: Vec<egui::Pos2> = bins
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let t = i as f32 / (count - 1).max(1) as f32;
            let x = plot_rect.left() + t * plot_rect.width();
            let y = plot_rect.bottom() - 4.0 - (plot_h - 10.0) * (b.2 as f32 / peak);
            egui::pos2(x, y)
        })
        .collect();

    let mut curve_pts = Vec::new();
    for i in 0..pts.len().saturating_sub(1) {
        let p0 = pts[i];
        let p3 = pts[i + 1];
        let mid = (p0.x + p3.x) * 0.5;
        let p1 = egui::pos2(mid, p0.y);
        let p2 = egui::pos2(mid, p3.y);
        for s in 0..=8 {
            let t = s as f32 / 8.0;
            let it = 1.0 - t;
            let x = it * it * it * p0.x
                + 3.0 * it * it * t * p1.x
                + 3.0 * it * t * t * p2.x
                + t * t * t * p3.x;
            let y = it * it * it * p0.y
                + 3.0 * it * it * t * p1.y
                + 3.0 * it * t * t * p2.y
                + t * t * t * p3.y;
            curve_pts.push(egui::pos2(x, y));
        }
    }
    for w in curve_pts.windows(2) {
        let mesh = egui::epaint::Mesh {
            indices: vec![0, 1, 2, 0, 2, 3],
            vertices: vec![
                egui::epaint::Vertex {
                    pos: w[0],
                    uv: egui::epaint::WHITE_UV,
                    color: Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 62),
                },
                egui::epaint::Vertex {
                    pos: w[1],
                    uv: egui::epaint::WHITE_UV,
                    color: Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 62),
                },
                egui::epaint::Vertex {
                    pos: egui::pos2(w[1].x, plot_rect.bottom()),
                    uv: egui::epaint::WHITE_UV,
                    color: Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 4),
                },
                egui::epaint::Vertex {
                    pos: egui::pos2(w[0].x, plot_rect.bottom()),
                    uv: egui::epaint::WHITE_UV,
                    color: Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 4),
                },
            ],
            texture_id: egui::TextureId::default(),
        };
        painter.add(egui::Shape::mesh(mesh));
    }
    let len = curve_pts.len().max(1) as f32;
    for (idx, w) in curve_pts.windows(2).enumerate() {
        let t = idx as f32 / len;
        let col = if t < 0.66 {
            lerp_color(Color32::from_rgb(106, 202, 245), pal.accent, t / 0.66)
        } else {
            lerp_color(pal.accent, Color32::from_rgb(197, 153, 255), (t - 0.66) / 0.34)
        };
        painter.line_segment([w[0], w[1]], Stroke::new(1.8_f32, col));
    }

    for (i, &p) in pts.iter().enumerate() {
        let active = *hovered_bin == Some(i);
        if bins[i].2 > 0 || active {
            painter.circle_filled(p, if active { 4.2 } else { 2.5 }, pal.accent);
            if active {
                painter.circle_filled(p, 2.0, Color32::WHITE);
            }
        }
    }

    ui.add_space(2.0);
    let label_positions: &[f32] = if daily {
        &[0.0, 0.333, 0.666, 1.0]
    } else {
        &[0.0, 0.25, 0.5, 0.75, 1.0]
    };
    let (axis_rect, _) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::hover());
    for &frac in label_positions {
        let idx = (frac * (count - 1) as f32).round() as usize;
        let align = if frac == 0.0 {
            Align2::LEFT_CENTER
        } else if frac == 1.0 {
            Align2::RIGHT_CENTER
        } else {
            Align2::CENTER_CENTER
        };
        ui.painter().text(
            egui::pos2(axis_rect.left() + frac * axis_rect.width(), axis_rect.center().y),
            align,
            &bins[idx].1,
            FontId::proportional(11.0),
            pal.text_muted,
        );
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

fn format_num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
