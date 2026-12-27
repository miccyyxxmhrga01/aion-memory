use super::*;
use egui::{pos2, vec2, Pos2, Ui};
use std::collections::BTreeMap;

pub struct Dashboard {
    pub map: Rect,
    pub recent: Rect,
    pub projects: Rect,
    pub assistants: Rect,
    pub counts: Rect,
    pub activity: Rect,
    pub actions: Rect,
}
impl Dashboard {
    pub fn new(screen: Rect) -> Self {
        let gap = (screen.width() * 0.014).clamp(10., 20.);
        let margin = gap + 4.;
        let bounds = screen.shrink(margin);
        let side = (screen.width() * 0.232).clamp(184., 350.);
        let left = bounds.left() + side;
        let right = bounds.right() - side;
        let shelf = bounds.bottom() - 122.;
        let top = screen.top() + 70.;
        let bottom = shelf - gap;
        let middle = (top + bottom - 42.) * 0.5;
        let area = |x, y, r, b| Rect::from_min_max(pos2(x, y), pos2(r, b));
        Self {
            map: area(left + gap, screen.top(), right - gap, shelf - 2.),
            recent: area(bounds.left(), top, left, bottom),
            projects: area(right, top, bounds.right(), middle - gap * 0.5),
            assistants: area(right, middle + gap * 0.5, bounds.right(), bottom - 42.),
            counts: area(bounds.left(), shelf, left, bounds.bottom()),
            activity: area(left + gap, shelf, right - gap, bounds.bottom()),
            actions: area(right, shelf, bounds.right(), bounds.bottom()),
        }
    }
}

fn content_rect(r: Rect) -> Rect {
    let pad = if r.width() < 220. { 12. } else { 18. };
    r.shrink2(vec2(pad, 14.))
}

fn label(ui: &Ui, pos: Pos2, anchor: Align2, text: impl ToString, size: f32, color: Color32) {
    ui.painter()
        .text(pos, anchor, text, FontId::proportional(size), color);
}
fn clipped(ui: &Ui, pos: Pos2, width: f32, text: &str, size: f32, color: Color32) {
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
fn row(ui: &Ui, r: Rect, id: impl std::hash::Hash) -> egui::Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn heading(ui: &Ui, r: Rect, p: &ThemePalette, title: &str) -> Rect {
    label(
        ui,
        r.left_top() + vec2(0., 10.),
        Align2::LEFT_CENTER,
        title,
        17.,
        p.text,
    );
    let mut body = r;
    body.min.y += 31.;
    body
}
fn band(r: Rect, i: usize, n: usize) -> Rect {
    let h = r.height() / n as f32;
    Rect::from_min_size(r.min + vec2(0., h * i as f32), vec2(r.width(), h))
}
fn browse(kind: Option<Kind>, assistant: Option<String>) -> HomeAction {
    HomeAction::Browse { kind, assistant }
}

fn recent(
    ui: &Ui,
    r: Rect,
    p: &ThemePalette,
    snap: &VaultSnapshot,
    action: &mut Option<HomeAction>,
) {
    let r = content_rect(r);
    let body = heading(
        ui,
        r,
        p,
        if r.width() < 218. {
            "Recent"
        } else {
            "Recent memories"
        },
    );
    let all = Rect::from_min_size(r.right_top() - vec2(52., 2.), vec2(52., 24.));
    if row(ui, all, "all").clicked() {
        *action = Some(browse(None, None));
    }
    label(
        ui,
        all.right_center(),
        Align2::RIGHT_CENTER,
        "View all",
        12.,
        p.accent,
    );
    let capacity = (body.height() / 64.).floor().max(1.) as usize;
    if snap.summaries.is_empty() {
        label(
            ui,
            body.center(),
            Align2::CENTER_CENTER,
            "No memories yet",
            13.,
            p.text_muted,
        );
    }
    let now = Local::now();
    for (i, note) in snap.summaries.iter().take(capacity).enumerate() {
        let line = band(body, i, capacity);
        if row(ui, line, ("recent", i))
            .on_hover_text(&note.display_title)
            .clicked()
        {
            *action = Some(HomeAction::OpenNote(note.path.clone()));
        }
        let dot = match note.metadata.kind {
            Kind::Core => theme::CORE_COLOR,
            Kind::Episodic => theme::SESSION_COLOR,
            Kind::Entity => theme::ENTITY_COLOR,
        };
        let x = line.left() + 15.;
        let y = line.center().y;
        ui.painter().circle_filled(pos2(x - 11., y - 9.), 3.3, dot);
        clipped(
            ui,
            pos2(x, y - 9.),
            line.width() - 16.,
            &note.display_title,
            14.5,
            p.text,
        );
        let elapsed = (now.timestamp_millis() - note.mtime_ms).max(0) / 60_000;
        let when = match elapsed {
            0 => "Now".into(),
            1..=59 => format!("{elapsed}m ago"),
            60..=1439 => format!("{}h ago", elapsed / 60),
            _ => Local
                .timestamp_millis_opt(note.mtime_ms)
                .single()
                .unwrap_or(now)
                .format("%b %d")
                .to_string(),
        };
        let source = note
            .assistant
            .as_deref()
            .or(note.project.as_deref())
            .unwrap_or("Local");
        clipped(
            ui,
            pos2(x, y + 11.),
            line.width() - 80.,
            source,
            11.8,
            p.text_secondary,
        );
        label(
            ui,
            pos2(line.right(), y + 11.),
            Align2::RIGHT_CENTER,
            when,
            11.5,
            p.text_muted,
        );
    }
}

fn rankings(
    ui: &Ui,
    r: Rect,
    p: &ThemePalette,
    snap: &VaultSnapshot,
    projects: bool,
    action: &mut Option<HomeAction>,
) {
    let r = content_rect(r);
    let body = heading(
        ui,
        r,
        p,
        if projects {
            "Top projects"
        } else {
            "Assistants"
        },
    );
    label(
        ui,
        r.right_top() + vec2(0., 10.),
        Align2::RIGHT_CENTER,
        "Notes",
        11.5,
        p.text_muted,
    );
    let mut items: Vec<(&str, usize)> = if projects {
        let mut counts = BTreeMap::new();
        for name in snap
            .summaries
            .iter()
            .filter_map(|s| s.project.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            *counts.entry(name).or_insert(0) += 1;
        }
        counts.into_iter().collect()
    } else {
        snap.assistants
            .iter()
            .map(|(a, c)| (a.as_str(), *c))
            .collect()
    };
    items.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    if items.is_empty() {
        label(
            ui,
            body.center(),
            Align2::CENTER_CENTER,
            if projects {
                "No projects yet"
            } else {
                "No attributed notes"
            },
            12.,
            p.text_muted,
        );
        return;
    }
    let n = ((body.height() / 29.).floor() as usize)
        .clamp(1, if projects { 5 } else { 4 })
        .min(items.len());
    let colors = [
        theme::CORE_COLOR,
        theme::SESSION_COLOR,
        theme::ENTITY_COLOR,
        theme::AMBER,
        theme::CORE_COLOR,
    ];
    let mut rows = body;
    rows.max.y = rows.max.y.min(body.min.y + 46. * n as f32);
    for (i, &(name, count)) in items.iter().take(n).enumerate() {
        let line = band(rows, i, n);
        let resp = row(ui, line, ("ranking", projects, i)).on_hover_text(name);
        if resp.clicked() {
            *action = Some(if projects {
                HomeAction::Project(name.into())
            } else {
                browse(None, Some(name.into()))
            });
        }
        let y = line.center().y;
        let x = line.left();
        if projects {
            let stroke = Stroke::new(1.35_f32, p.accent);
            let a = pos2(x + 1., y - 5.);
            ui.painter().rect_stroke(
                Rect::from_min_size(a, vec2(15., 11.)),
                2,
                stroke,
                StrokeKind::Inside,
            );
            ui.painter()
                .line_segment([a + vec2(1., -1.), a + vec2(6., -1.)], stroke);
            clipped(
                ui,
                pos2(x + 26., y),
                line.width() - 64.,
                name,
                13.,
                p.text_secondary,
            );
        } else {
            let w = (line.width() * 0.43).max(80.);
            clipped(ui, pos2(x, y), w - 4., name, 13., p.text_secondary);
            let bar = Rect::from_min_max(pos2(x + w, y - 2.5), pos2(line.right() - 33., y + 2.5));
            ui.painter().rect_filled(bar, 3, p.surface_hover);
            let size = vec2(
                (bar.width() * count as f32 / items[0].1.max(1) as f32).max(4.),
                5.,
            );
            ui.painter()
                .rect_filled(Rect::from_min_size(bar.min, size), 3, colors[i]);
        }
        label(
            ui,
            line.right_center(),
            Align2::RIGHT_CENTER,
            format_num(count),
            13.,
            p.text,
        );
    }
}

fn totals(
    ui: &Ui,
    r: Rect,
    p: &ThemePalette,
    snap: &VaultSnapshot,
    action: &mut Option<HomeAction>,
) {
    let r = content_rect(r);
    let c = &snap.counts;
    let head = Rect::from_min_size(r.min, vec2(r.width(), 32.));
    if row(ui, head, "total").clicked() {
        *action = Some(browse(None, None));
    }
    let num = ui.painter().text(
        head.left_center(),
        Align2::LEFT_CENTER,
        format_num(c.total),
        FontId::proportional(27.),
        p.text,
    );
    label(
        ui,
        num.right_center() + vec2(7., 3.),
        Align2::LEFT_CENTER,
        if c.total == 1 { "memory" } else { "memories" },
        13.,
        p.text_secondary,
    );
    let bar = Rect::from_min_size(r.min + vec2(0., 41.), vec2(r.width(), 5.));
    ui.painter().rect_filled(bar, 3, p.surface_hover);
    let mut x = r.min.x;
    for (i, (name, num, kind, col)) in [
        ("Core", c.core, Kind::Core, theme::CORE_COLOR),
        ("Sessions", c.episodic, Kind::Episodic, theme::SESSION_COLOR),
        ("Entities", c.entity, Kind::Entity, theme::ENTITY_COLOR),
    ]
    .into_iter()
    .enumerate()
    {
        let width = bar.width() * num as f32 / c.total.max(1) as f32;
        if width > 0. {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(x, bar.top()), vec2(width, 5.)),
                2,
                col,
            );
        }
        x += width;
        let slot = Rect::from_min_size(
            r.min + vec2(r.width() * i as f32 / 3., 54.),
            vec2(r.width() / 3., 41.),
        );
        if row(ui, slot, ("kind", i)).clicked() {
            *action = Some(browse(Some(kind), None));
        }
        label(
            ui,
            slot.left_top() + vec2(0., 10.),
            Align2::LEFT_CENTER,
            name,
            if r.width() < 190. { 10.8 } else { 12. },
            col,
        );
        label(
            ui,
            slot.left_bottom() - vec2(0., 9.),
            Align2::LEFT_CENTER,
            format_num(num),
            15.,
            p.text,
        );
    }
}

fn actions(ui: &Ui, r: Rect, p: &ThemePalette, action: &mut Option<HomeAction>) {
    let r = content_rect(r);
    let ask = Rect::from_min_size(r.min, vec2(r.width(), 43.));
    let new = Rect::from_min_max(r.min + vec2(0., 53.), r.max - vec2(51., 0.));
    let tools = Rect::from_min_max(new.right_top() + vec2(10., 0.), r.max);
    for (i, rect) in [ask, new, tools].into_iter().enumerate() {
        let resp = ui
            .interact(rect, ui.id().with(("action", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let center = rect.center();
        match i {
            0 => {
                let lens = center - vec2(42., 1.);
                let stroke = Stroke::new(1.7_f32, p.accent);
                ui.painter().circle_stroke(lens, 5.5, stroke);
                ui.painter()
                    .line_segment([lens + vec2(4., 4.), lens + vec2(8., 8.)], stroke);
                label(
                    ui,
                    center + vec2(10., 0.),
                    Align2::CENTER_CENTER,
                    "Ask Aion",
                    18.,
                    p.accent,
                );
                if resp.clicked() {
                    *action = Some(HomeAction::OpenExplore);
                }
            }
            1 => {
                label(
                    ui,
                    center,
                    Align2::CENTER_CENTER,
                    "+  New memory",
                    if rect.width() < 120. { 12. } else { 13.5 },
                    p.text,
                );
                if resp.clicked() {
                    *action = Some(HomeAction::OpenNewMemory);
                }
            }
            _ => {
                for dx in [-4., 4.] {
                    for dy in [-4., 4.] {
                        ui.painter().rect_stroke(
                            Rect::from_center_size(center + vec2(dx, dy), Vec2::splat(5.7)),
                            1,
                            Stroke::new(1.3_f32, p.text_secondary),
                            StrokeKind::Inside,
                        );
                    }
                }
                if resp.on_hover_text("Tools").clicked() {
                    *action = Some(HomeAction::OpenTools);
                }
            }
        }
    }
}

impl Dashboard {
    pub fn draw(
        &self,
        ui: &mut Ui,
        p: &ThemePalette,
        snap: &VaultSnapshot,
        range: &mut ActivityRange,
        hovered: &mut Option<usize>,
        action: &mut Option<HomeAction>,
    ) {
        recent(ui, self.recent, p, snap, action);
        rankings(ui, self.projects, p, snap, true, action);
        rankings(ui, self.assistants, p, snap, false, action);
        totals(ui, self.counts, p, snap, action);
        actions(ui, self.actions, p, action);
        let rect = content_rect(self.activity);
        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(rect);
                ui.spacing_mut().item_spacing.y = 2.;
                draw_activity_chart(ui, p, snap, rect.width(), range, hovered);
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chart_dates_fit_in_compact_layout() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx);
        theme::apply_theme(&ctx, theme::AppTheme::Night);
        let snap = VaultSnapshot {
            mode: aion_core::VaultMode::Starter,
            vault_path: String::new(),
            counts: Default::default(),
            summaries: vec![],
            nodes: vec![],
            overviews: vec![],
            assistants: vec![("Antigravity".into(), 1)],
        };
        for size in [vec2(760., 560.), vec2(1086., 580.), vec2(1280., 760.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let layout = Dashboard::new(screen);
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        layout.draw(
                            ui,
                            &theme::AppTheme::Night.palette(),
                            &snap,
                            &mut ActivityRange::Days7,
                            &mut None,
                            &mut None,
                        );
                    });
            });
            let mut dates = 0;
            for shape in frame.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    if layout.activity.contains(text.pos) && text.pos.y > layout.activity.center().y
                    {
                        dates += 1;
                        assert!(shape
                            .clip_rect
                            .expand(1.)
                            .contains_rect(text.galley.rect.translate(text.pos.to_vec2())));
                    }
                }
            }
            assert_eq!(dates, 4);
        }
    }
    #[test]
    fn dashboard_sections_fit_around_map() {
        for (w, h) in [
            (760., 560.),
            (1086., 580.),
            (1280., 760.),
            (1920., 1080.),
            (900., 1200.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let d = Dashboard::new(screen);
            let areas = [
                d.map,
                d.recent,
                d.projects,
                d.assistants,
                d.counts,
                d.activity,
                d.actions,
            ];
            for (i, r) in areas.iter().enumerate() {
                assert!(r.is_positive() && screen.contains_rect(*r));
                assert!(areas[..i].iter().all(|other| !other.intersects(*r)));
            }
            assert!((d.map.center().x - w / 2.).abs() < 0.01);
        }
    }
}
