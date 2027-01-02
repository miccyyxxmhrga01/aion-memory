use super::{Point, Projection, Scene, ThemePalette};
use eframe::egui::{
    self, epaint::CubicBezierShape, vec2, Color32, FontId, Mesh, Painter, Pos2, Rect, Stroke,
};
// Pale blue for earlier layers, warmer whites for recent events.
fn time_tint(layer: usize, count: usize) -> Color32 {
    let t = layer as f32 / count.saturating_sub(1).max(1) as f32;
    let a = Color32::from_rgb(97, 171, 247);
    let b = Color32::from_rgb(191, 217, 255);
    let c = Color32::from_rgb(255, 200, 139);
    if t < 0.65 {
        a.lerp_to_gamma(b, t / 0.65)
    } else {
        b.lerp_to_gamma(c, (t - 0.65) / 0.35)
    }
}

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
                time_tint(left.layer, scene.dates.len())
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
            if strength < 0.004 {
                continue;
            }
            let (p, q) = (self.points[a].pos, self.points[b].pos);
            let d = q - p;
            if d.length_sq() < 1. {
                continue;
            }
            if self.camera.mix[0] > 0.02 && self.camera.mix[0] < 0.98 {
                continue;
            }
            if self.camera.mix[0] > 0.5 {
                // Follow a short arc in the model's orbital plane. Clip each
                // segment against the projected hot annulus as well as the core.
                let alpha = if lit {
                    0.46
                } else if self.focus.is_some() {
                    0.016
                } else {
                    0.072
                };
                let ink = Color32::from_rgb(255, 221, 173).gamma_multiply(alpha);
                let stroke = Stroke::new(if lit { 0.82_f32 } else { 0.57 }, ink);
                let mut prev = None;
                for k in 0..=36 {
                    let t = k as f32 / 36.;
                    let pos = self.camera.orbital_arc(left.galaxy, right.galaxy, t);
                    if let (Some(a), Some(b)) = (prev, pos) {
                        self.painter.line_segment([a, b], stroke);
                    }
                    prev = pos;
                }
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
            let tint = if self.camera.mix[0] > 0.5 || p.hot {
                scene.stars[i].tint
            } else {
                time_tint(scene.stars[i].layer, scene.dates.len())
            };
            let strength = if !p.active {
                0.14
            } else if self.focus.is_some() && !p.hot {
                0.34
            } else {
                1.
            };
            let radius = if p.hot {
                3.2
            } else if self.busy {
                2.1
            } else {
                let degree = scene.neighbors[i]
                    .iter()
                    .filter(|&&j| self.points[j].active)
                    .take(8)
                    .count();
                1.73 + degree as f32 * 0.095 + p.depth.clamp(-0.84, 0.84)
            };
            let (radius, tint) = if self.camera.mix[0] > 0.5 {
                let seed = super::hash(&scene.stars[i].path);
                let size = 0.83 + (seed % 101) as f32 * 0.006 + 0.18 * p.depth;
                let hot = if self.focus == Some(i) {
                    0.67
                } else if p.hot {
                    0.28
                } else {
                    0.
                };
                let warm = Color32::from_rgb(255, 192, 118);
                (size + hot, if p.hot { tint } else { warm })
            } else {
                (radius, tint)
            };
            if let Some(mesh) = &mut halos {
                let span = radius
                    * if self.camera.mix[0] > 0.5 {
                        10.
                    } else if self.busy {
                        12.
                    } else {
                        18.
                    };
                mesh.add_rect_with_uv(
                    Rect::from_center_size(p.pos, vec2(span, span)),
                    Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                    light(
                        tint,
                        strength * (0.64 + 0.38 * self.camera.mix[0]) * scene.pulse,
                    ),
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
        dots.sort_unstable_by(|a, b| a.0.depth.total_cmp(&b.0.depth));
        for (p, tint, r, strength, changed) in dots {
            if self.camera.mix[0] > 0.5 {
                let core = Color32::from_rgb(255, 244, 214);
                let intensity = 0.65 + 0.35 * (r / 1.7).min(1.);
                self.painter
                    .circle_filled(p.pos, r, core.gamma_multiply(strength * intensity));
                continue;
            }
            self.painter
                .circle_filled(p.pos, r, tint.gamma_multiply(strength));
            if p.active {
                self.painter.circle_filled(
                    p.pos,
                    r * 0.74,
                    light(Color32::WHITE, strength * scene.pulse),
                );
                if p.hot && !self.busy && scene.glow {
                    self.painter.circle_stroke(
                        p.pos,
                        r + 1.65,
                        Stroke::new(0.65_f32, light(tint, strength * 0.88)),
                    );
                }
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
            if self.camera.mix[0] > 0.5 {
                return;
            }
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
        if self.camera.mix[2] < 0.95 {
            return;
        }
        let names = &scene.dates;
        let mut bounds = vec![Rect::NOTHING; names.len()];
        for (star, p) in scene
            .stars
            .iter()
            .zip(self.points)
            .filter(|(_, p)| p.drawn && p.active)
        {
            let i = star.layer;
            bounds[i].extend_with(p.pos);
        }
        // Cap the number of text layouts on vaults with many distinct tags/days.
        let stride = names.len().div_ceil(9).max(1);
        for (i, area) in bounds.into_iter().enumerate().step_by(stride) {
            if !area.is_negative() {
                label(area, &names[i], self.pal.text_secondary, true);
            }
        }
    }
}
