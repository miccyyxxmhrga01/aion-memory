//! Immutable geometry per selection, projected into the native egui/wgpu pass.
use crate::nerve_routes::Bundle;
use crate::{
    sculpture::{PlacedNode, Vec3},
    theme::ThemePalette,
};
use aion_core::{
    lens::{Index, DOMAINS},
    VaultSnapshot,
};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Rect, Stroke, Ui};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::TAU;

fn model_position(p: Vec3) -> Vec3 {
    // Give the cortex most of the available height. Apply exactly the same
    // continuous transform to each star and every sample along its nerve.
    let crown = ((-p.y - 100.) / 100.).clamp(0., 1.);
    let y = 148. + (p.y + 125.) * if p.y < -125. { 2.02 } else { 0.46 };
    Vec3::new(
        (p.x * (1.08 + crown) + 22. * crown) / 462.,
        y / 462.,
        p.z * (1. + 0.58 * crown) / 462.,
    )
}

fn hash(s: &str) -> u32 {
    s.bytes()
        .fold(2166136261, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}
pub fn color(domain: &str) -> Color32 {
    let rgb = match DOMAINS.iter().position(|d| *d == domain) {
        Some(0) => [255, 116, 201],
        Some(1) => [94, 155, 255],
        Some(2) => [255, 94, 103],
        Some(3) => [186, 137, 255],
        Some(4) => [95, 239, 159],
        Some(5) => [255, 153, 83],
        Some(6) => [66, 231, 245],
        Some(7) => [248, 231, 98],
        Some(8) => [194, 235, 121],
        Some(9) => [192, 212, 255],
        _ if domain == "Unclassified" => [147, 164, 182],
        _ => {
            return egui::ecolor::Hsva::new((hash(domain) % 360) as f32 / 360., 0.59, 1., 1.).into()
        }
    };
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

pub(super) struct Star {
    pub path: String,
    pub title: String,
    domain: String,
    tint: Color32,
    galaxy: Vec3,
    anatomy: Vec3,
    branch: Vec<usize>,
}
struct Cluster {
    name: String,
    center: Vec3,
    radius: f32,
    count: usize,
}
#[derive(Default)]
pub(super) struct Scene {
    stars: Vec<Star>,
    links: Vec<(usize, usize)>,
    neighbors: Vec<Vec<usize>>,
    clusters: Vec<Cluster>,
    pub brain: bool,
    pub routes: Option<Bundle>,
    pub list_hover: Option<String>,
    yaw: f32,
    pitch: f32,
    log_zoom: f32,
    pan: egui::Vec2,
}
pub(super) struct Pick {
    pub hovered: Option<String>,
    pub clicked: Option<String>,
}

impl Scene {
    pub fn reset(&mut self) {
        self.yaw = 0.;
        self.pitch = 0.;
        self.log_zoom = 0.;
        self.pan = egui::Vec2::ZERO;
    }
    pub fn rebuild(
        &mut self,
        ix: &Index,
        ids: &[usize],
        snap: &VaultSnapshot,
        placed: &[PlacedNode],
        domain: Option<&str>,
    ) {
        self.stars.clear();
        self.clusters.clear();
        self.list_hover = None;
        let positions: HashMap<_, _> = placed.iter().map(|n| (n.path.as_str(), n)).collect();
        let mut groups: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for &id in ids {
            let e = &ix.entries[id];
            groups
                .entry(domain.unwrap_or(&e.domains[0]))
                .or_default()
                .push(e);
        }
        let count = groups.len();
        let mut indices = HashMap::new();
        for (g, (name, mut members)) in groups.into_iter().enumerate() {
            members.sort_by_key(|e| hash(&e.note.metadata.id));
            let n = members.len();
            // Spiral packing keeps the centers separated at the resting camera angle.
            let angle = 2.399963 * g as f32 - 0.7;
            let radial = if count == 1 {
                0.
            } else {
                0.72 * ((g as f32 + 0.45) / count as f32).sqrt()
            };
            let center = Vec3::new(
                radial * angle.cos(),
                radial * angle.sin(),
                0.22 * (angle * 1.7).sin(),
            );
            let radius = if count == 1 {
                0.71
            } else {
                0.64 / (count as f32).sqrt()
            };
            self.clusters.push(Cluster {
                name: name.into(),
                center,
                radius,
                count: n,
            });
            for (j, e) in members.into_iter().enumerate() {
                let path = &e.note.path;
                let seed = hash(&e.note.metadata.id);
                let r = radius * (j as f32 / n as f32).sqrt();
                let t = j as f32 * 2.399963 + angle;
                let galaxy = Vec3::new(
                    center.x + r * t.cos(),
                    center.y + r * (t.sin() * 0.74 + 0.21 * t.cos()),
                    center.z + radius * ((seed % 997) as f32 / 997. - 0.5),
                );
                let anatomy = positions
                    .get(path.as_str())
                    .map(|n| model_position(n.tip))
                    .unwrap_or(galaxy);
                indices.insert(path.as_str(), self.stars.len());
                self.stars.push(Star {
                    path: path.clone(),
                    title: e.note.display_title.clone(),
                    domain: name.to_owned(),
                    tint: color(name),
                    galaxy,
                    anatomy,
                    branch: positions
                        .get(path.as_str())
                        .zip(self.routes.as_ref())
                        .map(|(n, r)| r.branch(n.thread_idx, n.tip))
                        .unwrap_or_default(),
                });
            }
        }
        let mut links = BTreeSet::new();
        for node in &snap.nodes {
            let Some(&a) = indices.get(node.path.as_str()) else {
                continue;
            };
            for path in &node.links {
                if let Some(&b) = indices.get(path.as_str()) {
                    if a != b {
                        links.insert((a.min(b), a.max(b)));
                    }
                }
            }
        }
        self.links = links.into_iter().collect();
        self.neighbors = vec![Vec::new(); self.stars.len()];
        for &(a, b) in &self.links {
            self.neighbors[a].push(b);
            self.neighbors[b].push(a);
        }
    }

    pub fn related(&self, path: &str) -> Vec<&Star> {
        let Some(i) = self.stars.iter().position(|s| s.path == path) else {
            return Vec::new();
        };
        self.neighbors[i]
            .iter()
            .map(|&id| &self.stars[id])
            .collect()
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        selected: Option<&str>,
        paused: bool,
        pal: &ThemePalette,
    ) -> Pick {
        let painter = ui.painter_at(rect);
        let view = rect.shrink2(vec2(8., 18.));
        let response = ui.allocate_rect(view, egui::Sense::click_and_drag());
        let shift = ui.input(|i| i.modifiers.shift);
        if response.dragged() {
            let delta = response.drag_delta();
            if shift || response.dragged_by(egui::PointerButton::Secondary) {
                self.pan += delta;
            } else {
                self.yaw += delta.x * 0.007;
                self.pitch = (self.pitch - delta.y * 0.006).clamp(-1.5, 1.5);
            }
        }
        if response.hovered() {
            let old = self.log_zoom.exp();
            self.log_zoom =
                (self.log_zoom + ui.input(|i| i.smooth_scroll_delta.y) * 0.004).clamp(-0.6, 2.1);
            if let Some(p) = response.hover_pos() {
                self.pan += (p - view.center() - self.pan) * (1. - self.log_zoom.exp() / old);
            }
        }
        if response.double_clicked() {
            self.reset();
        }
        let morph = if paused {
            self.brain as u8 as f32
        } else {
            ui.ctx()
                .animate_bool_with_time(ui.id().with("fold"), self.brain, 0.85)
        };
        let (sy, cy) = self.yaw.sin_cos();
        let (sx, cx) = self.pitch.sin_cos();
        let scale = 0.5 * view.width().min(view.height()) * self.log_zoom.exp();
        let aspect = (view.width() / view.height()).clamp(1., 1.6);
        let project = |p: Vec3| {
            let x = p.x * cy + p.z * sy;
            let z = p.z * cy - p.x * sy;
            let depth = z * cx + p.y * sx;
            let k = scale * 3.8 / (3.8 - depth).max(1.);
            (
                view.center() + self.pan + vec2(x, p.y * cx - z * sx) * k,
                depth,
            )
        };
        let points: Vec<_> = self
            .stars
            .iter()
            .map(|star| {
                let a = star.galaxy;
                let b = star.anatomy;
                project(Vec3::new(
                    a.x * aspect * (1. - morph) + b.x * morph,
                    a.y * (1. - morph) + b.y * morph,
                    a.z * (1. - morph) + b.z * morph,
                ))
            })
            .collect();
        // The hit test and the painter must agree on the representative in dense cells.
        let busy = points.len() > 500 || response.dragged();
        let mut cells = BTreeSet::new();
        let visible: Vec<_> = points
            .iter()
            .map(|(p, _)| {
                view.contains(*p) && (!busy || cells.insert(((p.x / 5.) as i32, (p.y / 5.) as i32)))
            })
            .collect();
        let nearest = response.hover_pos().and_then(|p| {
            points
                .iter()
                .enumerate()
                .map(|(i, (q, z))| (i, p.distance_sq(*q), z))
                .filter(|(i, d, _)| visible[*i] && *d < 115.)
                .min_by(|a, b| a.1.total_cmp(&b.1).then(b.2.total_cmp(a.2)))
                .map(|(i, _, _)| i)
        });
        let focus = nearest.or_else(|| {
            self.list_hover
                .as_deref()
                .or(selected)
                .and_then(|p| self.stars.iter().position(|s| s.path == p))
        });
        let mut hot = vec![false; points.len()];
        if let Some(i) = focus {
            hot[i] = true;
            for &j in &self.neighbors[i] {
                hot[j] = true;
            }
        }
        let field = painter.with_clip_rect(view.intersect(painter.clip_rect()));
        let mut labels = Vec::new();
        if morph < 0.98 {
            for c in &self.clusters {
                let mut p = c.center;
                p.x *= aspect;
                let (pos, _) = project(p);
                let size = c.radius * scale;
                let col = color(&c.name);
                for layer in (1..=9).rev() {
                    let f = layer as f32 / 9.;
                    field.circle_filled(pos, size * 1.4 * f, glow(col, (1. - morph) * 0.008));
                }
                if self.clusters.len() < 18 && size > 23. && morph < 0.35 {
                    if !view.contains(pos) {
                        continue;
                    }
                    let mut label = pos - vec2(0., (size * 0.84 + 10.).min(0.41 * view.height()));
                    label.y = label.y.max(view.top() + 9.);
                    let text = field.layout_no_wrap(
                        format!("{}  ·  {}", c.name, c.count),
                        FontId::proportional(13.),
                        col,
                    );
                    let mut bounds = Rect::from_center_size(label, text.size());
                    if bounds.width() < view.width() {
                        bounds = bounds.translate(vec2(
                            (view.left() - bounds.left()).max(0.)
                                - (bounds.right() - view.right()).max(0.),
                            0.,
                        ));
                        if !labels.iter().any(|(r, _)| bounds.expand(2.).intersects(*r)) {
                            labels.push((bounds, text));
                        }
                    }
                }
            }
        }
        // Draw only resolved edges with both endpoints in this selection. Cap background work.
        let background = self
            .links
            .iter()
            .copied()
            .filter(|&(a, b)| focus != Some(a) && focus != Some(b))
            .take(if busy { 550 } else { 1800 });
        let foreground = focus
            .into_iter()
            .flat_map(|i| self.neighbors[i].iter().map(move |&j| (i, j)))
            .take(if busy { 128 } else { 320 });
        let mut seen = std::collections::HashSet::new();
        for (a, b) in foreground.chain(background) {
            let lit = focus == Some(a);
            let c = if lit {
                pal.accent
            } else if self.stars[a].domain == self.stars[b].domain {
                self.stars[a].tint
            } else {
                pal.text_secondary
            };
            let (p, q) = (points[a].0, points[b].0);
            if morph > 0.0 {
                if let Some(bundle) = &self.routes {
                    for (i, j) in bundle.route(&self.stars[a].branch, &self.stars[b].branch) {
                        if !seen.insert((i.min(j), i.max(j))) {
                            continue;
                        }
                        let from = project(model_position(bundle.point(i))).0;
                        let to = project(model_position(bundle.point(j))).0;
                        let intensity = morph
                            * if lit {
                                0.94
                            } else if focus.is_some() {
                                0.13
                            } else {
                                0.50
                            };
                        if !busy || lit {
                            field.line_segment(
                                [from, to],
                                Stroke::new(4_f32, glow(c, intensity * 0.14)),
                            );
                        }
                        field.line_segment(
                            [from, to],
                            Stroke::new(if lit { 1.7_f32 } else { 0.95_f32 }, glow(c, intensity)),
                        );
                    }
                }
                if morph >= 0.999 {
                    continue;
                }
            }
            if !view.intersects(Rect::from_two_pos(p, q)) {
                continue;
            }
            let d = q - p;
            let bend = d.rot90().normalized() * d.length().min(220.) * 0.15;
            let steps = if lit {
                24
            } else if busy {
                5
            } else {
                13
            };
            let mut prev = p;
            for j in 1..=steps {
                let t = j as f32 / steps as f32;
                let pos = p + d * t + bend * (TAU * t).sin();
                if lit {
                    field.line_segment(
                        [prev, pos],
                        Stroke::new(4_f32, glow(c, 0.11 * (1. - morph))),
                    );
                }
                field.line_segment(
                    [prev, pos],
                    Stroke::new(
                        if lit { 1.45_f32 } else { 0.8_f32 },
                        glow(
                            c,
                            (1. - morph)
                                * if lit {
                                    0.95
                                } else if focus.is_some() {
                                    0.048
                                } else if self.stars[a].domain == self.stars[b].domain {
                                    0.41
                                } else {
                                    0.155
                                },
                        ),
                    ),
                );
                prev = pos;
            }
        }
        for (i, (pos, z)) in points.iter().copied().enumerate() {
            if !view.contains(pos) {
                continue;
            }
            let bright = hot[i];
            if !bright && !visible[i] {
                continue;
            }
            let c = self.stars[i].tint;
            let r = if bright {
                3.5
            } else if busy {
                1.65
            } else {
                2.55 + z.clamp(-0.6, 0.6)
            };
            let strength = if !bright && focus.is_some() { 0.26 } else { 1. };
            for (width, alpha) in [(6., 0.035), (3.6, 0.082), (2., 0.23), (1., 0.92)] {
                if busy && !bright && width > 4. {
                    continue;
                }
                field.circle_filled(pos, r * width, glow(c, strength * alpha));
            }
            field.circle_filled(pos, r * 0.52, glow(Color32::WHITE, strength));
            if focus == Some(i) {
                field.circle_stroke(pos, 9., Stroke::new(1_f32, c));
            }
        }
        for (bounds, text) in labels {
            field.rect_filled(bounds.expand(3.), 4., pal.map_bg.gamma_multiply(0.86));
            field.galley(bounds.min, text, pal.text);
        }
        if let Some(i) = nearest {
            let star = &self.stars[i];
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!(
                    "{}\n{} · {} connections",
                    star.title,
                    star.domain,
                    self.neighbors[i].len()
                ));
        }
        painter.text(
            rect.center_bottom(),
            Align2::CENTER_BOTTOM,
            "Drag to orbit  ·  Shift + drag to pan  ·  Scroll to zoom",
            FontId::proportional(13.),
            pal.text_secondary,
        );
        let hovered = nearest.map(|i| self.stars[i].path.clone());
        Pick {
            clicked: if response.clicked() {
                hovered.clone()
            } else {
                None
            },
            hovered,
        }
    }
}
fn glow(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb_additive(
        (c.r() as f32 * f) as u8,
        (c.g() as f32 * f) as u8,
        (c.b() as f32 * f) as u8,
    )
}
