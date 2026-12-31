use super::{Point, Projection, Scene, ThemePalette};
use eframe::egui::{
    self, epaint::CubicBezierShape, vec2, Color32, FontId, Mesh, Painter, Pos2, Rect, Stroke,
};
use std::collections::HashSet;

pub(super) struct Frame<'a> {
    pub painter: &'a Painter,
    pub camera: &'a Projection,
    pub points: &'a [Point],
    pub pal: &'a ThemePalette,
    pub focus: Option<usize>,
    pub busy: bool,
}

fn light(color: Color32, strength: f32) -> Color32 {
    color.additive().gamma_multiply(strength)
}

// A single neutral opacity mask shared by every star. A mesh of textured quads
// gives each dot a soft halo without drawing many overlapping concentric discs.
fn halo(ctx: &egui::Context) -> egui::TextureHandle {
    const SIZE: usize = 96;
    let mut image = egui::ColorImage::new([SIZE, SIZE], Color32::TRANSPARENT);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        let coord = |p: usize| (p as f32 + 0.5) * 2. / SIZE as f32 - 1.;
        let r2 = coord(i % SIZE).powi(2) + coord(i / SIZE).powi(2);
        let alpha = 0.76 * (-80. * r2).exp() + 0.21 * (-14. * r2).exp() + 0.09 * (-5. * r2).exp();
        *pixel = Color32::from_white_alpha((255. * alpha) as u8);
    }
    ctx.load_texture("memory-halo", image, egui::TextureOptions::LINEAR)
}

impl Frame<'_> {
    pub(super) fn threads(&self, scene: &Scene) {
        let linked = |a: usize, b: usize| {
            self.points[a].present
                && self.points[b].present
                && (self.points[a].drawn || self.points[b].drawn)
        };
        let active = |a: usize, b: usize| self.points[a].active && self.points[b].active;
        // Visit selected edges first so neither a crowded graph nor a shared nerve
        // can consume the budget and hide the user's actual links.
        let focus = self
            .focus
            .into_iter()
            .flat_map(|i| scene.neighbors[i].iter().map(move |&j| (i, j)))
            .filter(|&(a, b)| linked(a, b) && active(a, b));
        let rest = scene
            .links
            .iter()
            .copied()
            .filter(|&(a, b)| linked(a, b) && self.focus != Some(a) && self.focus != Some(b));
        let main = rest.clone().filter(|&(a, b)| active(a, b));
        let faint = rest.filter(|&(a, b)| !active(a, b));
        let mut seen = HashSet::new();
        for (a, b) in focus
            .chain(main)
            .chain(faint)
            .take(if self.busy { 650 } else { 1800 })
        {
            let (left, right) = (&scene.stars[a], &scene.stars[b]);
            let lit = self.focus == Some(a);
            let local = left.group == right.group;
            let color = if lit {
                self.pal.accent
            } else if local {
                left.tint
            } else {
                self.pal.text_secondary
            };
            let strength = if lit {
                0.93
            } else if !active(a, b) {
                0.048
            } else if self.focus.is_some() {
                0.11
            } else if local {
                0.40
            } else {
                0.14
            };
            // The direct trace follows its moving endpoints. Ease it into the shared,
            // deduplicated anatomical routes only as the stars approach their sites.
            let strength = if !lit {
                // Timelines overlay different dates. Keep the dense vertical weave behind
                // each layer, with paths touching today's recorded events still visible.
                let today = !scene.activity.is_empty()
                    && (scene.activity.contains(&left.path)
                        || scene.activity.contains(&right.path));
                strength * (1. - self.camera.mix[2] * if today { 0.2 } else { 0.78 })
            } else {
                strength
            };
            let mut routed = false;
            let nerve = ((self.camera.mix[1] - 0.9) * 10.).clamp(0., 1.);
            if nerve > 0. {
                if let Some(routes) = &scene.routes {
                    for (i, j) in routes.route(&left.branch, &right.branch) {
                        routed = true;
                        if !seen.insert((i.min(j), i.max(j))) {
                            continue;
                        }
                        let ends = [i, j].map(|ix| self.camera.nerve(routes.point(ix)));
                        let alpha = nerve
                            * if !local && !lit {
                                strength * 1.65
                            } else {
                                strength
                            };
                        if scene.glow && (!self.busy || lit) {
                            self.painter
                                .line_segment(ends, Stroke::new(4_f32, light(color, alpha * 0.13)));
                        }
                        self.painter.line_segment(
                            ends,
                            Stroke::new(if lit { 1.6_f32 } else { 1_f32 }, light(color, alpha)),
                        );
                    }
                }
            }
            let strength = if routed {
                strength * (1. - nerve)
            } else {
                strength
            };
            if strength < 0.004 {
                continue;
            }
            let (p, q) = (self.points[a].pos, self.points[b].pos);
            let d = q - p;
            if d.length_sq() < 1. {
                continue;
            }
            let stroke = Stroke::new(
                if lit { 1.55_f32 } else { 0.92_f32 },
                light(color, strength),
            );
            if self.busy && !lit {
                self.painter.line_segment([p, q], stroke);
                continue;
            }
            let arc =
                d.rot90().normalized() * d.length().min(225.) * if local { 0.21 } else { 0.13 };
            let pull = (self.camera.center - p.lerp(q, 0.5)) * if local { 0. } else { 0.12 };
            let time = self.camera.mix[2];
            let bend = (arc + pull) * (1. - time) + vec2(0., d.y * 0.31) * time;
            let curve = |stroke| {
                CubicBezierShape::from_points_stroke(
                    [p, p + d * 0.29 + bend, q - d * 0.29 + bend * 0.53, q],
                    false,
                    Color32::TRANSPARENT,
                    stroke,
                )
            };
            if scene.glow && (lit || local && active(a, b)) {
                self.painter
                    .add(curve(Stroke::new(4_f32, light(color, strength * 0.115))));
            }
            self.painter.add(curve(stroke));
        }
    }

    pub(super) fn stars(&self, scene: &mut Scene) {
        let mut halos = scene.glow.then(|| {
            let handle = scene.halo.get_or_insert_with(|| halo(self.painter.ctx()));
            Mesh::with_texture(handle.id())
        });
        // Submit all halos in one draw before the sharp cores, so they do not
        // wash out the foreground when several points project onto one place.
        let mut dots = Vec::with_capacity(self.points.len());
        for (i, p) in self.points.iter().enumerate().filter(|(_, p)| p.drawn) {
            let tint = scene.stars[i].tint;
            let strength = if !p.active {
                0.14
            } else if self.focus.is_some() && !p.hot {
                0.34
            } else {
                1.
            };
            let radius = if p.hot {
                4.1
            } else if self.busy {
                2.1
            } else {
                let degree = scene.neighbors[i]
                    .iter()
                    .filter(|&&j| self.points[j].active)
                    .take(8)
                    .count();
                2.55 + degree as f32 * 0.13 + p.depth.clamp(-0.65, 0.65)
            };
            if let Some(mesh) = &mut halos {
                let span = radius * if self.busy { 11. } else { 15. };
                mesh.add_rect_with_uv(
                    Rect::from_center_size(p.pos, vec2(span, span)),
                    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                    light(tint, strength * 0.66),
                );
            }
            let changed = p.active && scene.activity.contains(&scene.stars[i].path);
            dots.push((p, tint, radius, strength, changed));
        }
        if let Some(mesh) = halos {
            if !mesh.is_empty() {
                self.painter.add(mesh);
            }
        }
        for (p, tint, r, strength, changed) in dots {
            self.painter
                .circle_filled(p.pos, r, tint.gamma_multiply(strength));
            if p.active {
                self.painter
                    .circle_filled(p.pos, r * 0.48, light(Color32::WHITE, strength * 0.85));
            }
            if changed {
                self.painter.circle_stroke(
                    p.pos,
                    r + 2.9,
                    Stroke::new(1_f32, light(tint, 0.74 * strength)),
                );
            }
        }
        if let Some(i) = self.focus.filter(|&i| self.points[i].drawn) {
            self.painter.circle_stroke(
                self.points[i].pos,
                9.5,
                Stroke::new(1.35_f32, scene.stars[i].tint),
            );
        }
    }

    pub(super) fn labels(&self, scene: &Scene) {
        let mut used = Vec::new();
        let view = self.painter.clip_rect().shrink(5.);
        let mut label = |area: Rect, name: &str, color: Color32, date: bool| {
            let title = if name.chars().count() > 33 {
                format!("{}…", name.chars().take(32).collect::<String>())
            } else {
                name.to_owned()
            };
            let text = self
                .painter
                .layout_no_wrap(title, FontId::proportional(13.5), color);
            let size = text.size();
            let top = area.center_top() - vec2(0., size.y * 0.5 + 11.);
            let bottom = area.center_bottom() + vec2(0., size.y * 0.5 + 11.);
            let left = area.left_center() - vec2(size.x * 0.5 + 13., 0.);
            let right = area.right_center() + vec2(size.x * 0.5 + 13., 0.);
            let candidates = if date {
                [left, right, top, bottom]
            } else {
                [top, bottom, right, left]
            };
            for center in candidates {
                let area = Rect::from_center_size(center, size);
                if !view.contains_rect(area)
                    || used.iter().any(|r| area.expand(6.).intersects(*r))
                    || self
                        .points
                        .iter()
                        .any(|p| p.drawn && area.expand(8.).contains(p.pos))
                {
                    continue;
                }
                used.push(area);
                self.painter
                    .rect_filled(area.expand(2.), 3., self.pal.map_bg.gamma_multiply(0.84));
                self.painter.galley(area.min, text, color);
                break;
            }
        };
        if let Some(i) = self.focus.filter(|&i| self.points[i].drawn) {
            let pos = self.points[i].pos;
            label(
                Rect::from_two_pos(pos, pos).expand(4.),
                &scene.stars[i].title,
                self.pal.text,
                false,
            );
        }
        let [galaxy, _, time] = self.camera.mix;
        if galaxy < 0.95 && time < 0.95 {
            return;
        }
        let dates = time >= 0.95;
        let names = if dates { &scene.dates } else { &scene.groups };
        let mut bounds = vec![Rect::NOTHING; names.len()];
        for (star, p) in scene
            .stars
            .iter()
            .zip(self.points)
            .filter(|(_, p)| p.drawn && p.active)
        {
            let i = if dates { star.layer } else { star.group };
            bounds[i].extend_with(p.pos);
        }
        // Cap the number of text layouts on vaults with many distinct tags/days.
        let stride = names.len().div_ceil(if dates { 9 } else { 36 }).max(1);
        for (i, area) in bounds.into_iter().enumerate().step_by(stride) {
            if !area.is_negative() {
                let name = &names[i];
                label(
                    area,
                    name,
                    if dates {
                        self.pal.text_secondary
                    } else {
                        super::color(name)
                    },
                    dates,
                );
            }
        }
    }
}
