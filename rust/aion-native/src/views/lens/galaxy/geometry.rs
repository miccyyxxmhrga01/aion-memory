//! Compute layouts once. Time travel changes visibility, never a star's position in its layer.
use super::{Form, Star};
use crate::sculpture::Vec3;
use chrono::NaiveDate;
use eframe::egui::{self, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeMap;

const GOLDEN_ANGLE: f32 = 2.399_963;

pub(super) fn model_position(p: Vec3) -> Vec3 {
    // Keep the crown, spine and roots at their natural proportions. Project the
    // same model-space curve for both memory sites and every shared fibre.
    let crown = ((-p.y - 110.) / 100.).clamp(0., 1.);
    let trunk = (1. - crown) * 14.;
    Vec3::new((p.x + 25. * crown - trunk) / 399., p.y / 430., p.z / 440.)
}

/// Each populated domain occupies a sector above the hot disk. Keeping
/// this radius in world units also keeps sparse vaults clear of the core.
pub(super) fn orbit(group: usize, groups: usize, rank: usize, count: usize, seed: u32) -> Vec3 {
    let sector = std::f32::consts::TAU / groups.max(1) as f32;
    let f = (rank as f32 + 0.5) / count as f32;
    let a = sector * (group as f32 + 0.79 * (f - 0.5)) - 0.29;
    let jitter = (seed % 997) as f32 / 997.;
    let r = 0.61 + 0.51 * ((rank as f32 * 0.618 + jitter * 0.22).fract());
    let (sin, cos) = a.sin_cos();
    Vec3::new(
        cos * r,
        (jitter - 0.52) * 0.31 + (a * 3.).sin() * 0.06,
        sin * r,
    )
}

pub(super) fn time_layers(stars: &mut [Star], include_undated: bool) -> Vec<String> {
    let mut layers: BTreeMap<NaiveDate, Vec<usize>> = BTreeMap::new();
    let mut undated = Vec::new();
    for (i, star) in stars.iter().enumerate() {
        match star.day {
            Some(d) => layers.entry(d).or_default().push(i),
            None => undated.push(i),
        }
    }
    let mut rows: Vec<_> = layers
        .into_iter()
        .map(|(d, ids)| (d.to_string(), ids))
        .collect();
    if include_undated && !undated.is_empty() {
        rows.push(("Undated".to_owned(), undated));
    }
    let span = rows.len().saturating_sub(1) as f32;
    for (row, (_, ids)) in rows.iter().enumerate() {
        let level = if span == 0. {
            0.
        } else {
            1.58 * (row as f32 / span - 0.5)
        };
        let slope = if span == 0. {
            0.32
        } else {
            (0.52 / span).min(0.14)
        };
        // Each date is a shallow tilted disc. Undated memories never receive a guessed date.
        for (rank, &i) in ids.iter().enumerate() {
            let r = ((rank as f32 + 0.37) / ids.len() as f32).sqrt();
            let (s, c) = (GOLDEN_ANGLE * (rank + row) as f32).sin_cos();
            let z = r * s;
            stars[i].timeline = Vec3::new(0.08 + 0.76 * r * c, level + slope * z, 0.73 * z);
            stars[i].layer = row;
        }
    }
    rows.into_iter().map(|(label, _)| label).collect()
}

impl Form {
    fn weights(self) -> [f32; 3] {
        match self {
            Self::Galaxy => [1., 0., 0.],
            Self::Brain => [0., 1., 0.],
            Self::Timeline => [0., 0., 1.],
        }
    }
}

#[derive(Default)]
pub(super) struct Morph {
    from: [f32; 3],
    target: Option<Form>,
    start: f64,
}

impl Morph {
    fn sample(&self, now: f64) -> [f32; 3] {
        let t = ((now - self.start) / 0.75).clamp(0., 1.) as f32;
        let t = t * t * (3. - 2. * t);
        let goal = self.target.unwrap_or_default().weights();
        std::array::from_fn(|i| self.from[i] * (1. - t) + goal[i] * t)
    }

    pub(super) fn tick(&mut self, now: f64, target: Form, animate: bool) -> [f32; 3] {
        if !animate || self.target.is_none() {
            self.from = target.weights();
            self.target = Some(target);
            self.start = now - 1.;
        } else if self.target != Some(target) {
            // Restart from the current mixture if the user changes their mind mid-transition.
            self.from = self.sample(now);
            self.target = Some(target);
            self.start = now;
        }
        self.sample(now)
    }

    pub(super) fn moving(&self, now: f64) -> bool {
        now < self.start + 0.75
    }
}

#[derive(Default)]
pub(super) struct Camera {
    pub yaw: f32,
    pub orbit_drag: bool,
    pitch: f32,
    log_zoom: f32,
    pan: Vec2,
    drag: Option<(Pos2, egui::PointerButton, bool)>,
}

impl Camera {
    pub(super) fn zoom(&mut self, factor: f32) {
        self.log_zoom = (self.log_zoom + factor.ln()).clamp(-0.6, 2.1);
    }
    pub(super) fn rotate_step(&mut self, delta: f32) {
        self.yaw += delta;
    }
    pub(super) fn interact(&mut self, response: &egui::Response) -> bool {
        if !response.enabled() {
            self.drag = None;
            return false;
        }
        // A quick drag may start and finish between two repaints. Retain the
        // actual press point and account for the final partial step on release.
        let (wheel, pinch, dragged) = response.ctx.input(|i| {
            let mut released = None;
            for event in &i.events {
                if let egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } = *event
                {
                    if pressed && response.rect.contains(pos) && response.contains_pointer() {
                        self.drag = Some((
                            pos,
                            button,
                            (modifiers.shift != self.orbit_drag)
                                || button == egui::PointerButton::Secondary,
                        ));
                    } else if !pressed && self.drag.is_some_and(|(_, b, _)| b == button) {
                        released = Some(pos);
                    }
                }
            }
            let mut moved = false;
            if let Some((last, button, orbit)) = self.drag {
                if let Some(current) = released.or_else(|| i.pointer.latest_pos()) {
                    let delta = current - last;
                    if response.dragged() || response.drag_stopped() || delta.length_sq() > 25. {
                        if orbit {
                            self.yaw += delta.x * 0.007;
                            self.pitch = (self.pitch - delta.y * 0.006).clamp(-1.5, 1.5);
                        } else {
                            self.pan += delta;
                        }
                        moved = true;
                        self.drag = Some((current, button, orbit));
                    }
                }
                if released.is_some() || !i.pointer.button_down(button) || !i.focused {
                    self.drag = None;
                }
            }
            (i.smooth_scroll_delta.y, i.zoom_delta(), moved)
        });
        if let Some(pos) = response.hover_pos() {
            let old = self.log_zoom;
            self.log_zoom = (old + wheel * 0.004 + pinch.ln()).clamp(-0.6, 2.1);
            self.pan +=
                (pos - response.rect.center() - self.pan) * (1. - (self.log_zoom - old).exp());
        }
        if response.double_clicked() && !dragged {
            *self = Self::default();
        }
        dragged
    }
}

pub(super) struct Projection {
    pub mix: [f32; 3],
    pub center: Pos2,
    yaw: (f32, f32),
    pitch: (f32, f32),
    scale: f32,
    aspect: f32,
    pub growth: f32,
    pub disk: crate::accretion::View,
}

impl Projection {
    pub(super) fn new(cam: &Camera, view: Rect, mix: [f32; 3]) -> Self {
        let (sy, cy) = cam.yaw.sin_cos();
        let (sp, cp) = (0.255 + cam.pitch).sin_cos();
        let (sr, cr) = 0.683_f32.sin_cos();
        let u = [cy, 0., sy, 0.];
        let v = [-sy * sp, cp, cy * sp, 0.];
        let scale = 0.5 * view.width().min(view.height()) * cam.log_zoom.exp();
        let disk = crate::accretion::View {
            frame: [view.width(), view.height(), scale, 0.],
            center: [0., 0., mix[0], 5.4],
            right: std::array::from_fn(|i| u[i] * cr - v[i] * sr),
            down: std::array::from_fn(|i| u[i] * sr + v[i] * cr),
            towards: [-sy * cp, -sp, cy * cp, 0.],
        };
        Self {
            disk,
            mix,
            center: view.center() + cam.pan,
            yaw: cam.yaw.sin_cos(),
            pitch: cam.pitch.sin_cos(),
            scale,
            growth: 1.,
            aspect: (view.width() / view.height()).clamp(1., 1.78),
        }
    }

    pub(super) fn clear_controls(&mut self, view: Rect) {
        // Keep the right switcher clear of primary content.
        let w = view.width();
        let h = view.height();
        let flat = 1. - self.mix[1];
        let inset = (174. - (w - 0.71 * h) * 0.5).max(0.);
        self.center.x -= inset * self.mix[1] + 68. * flat;
        self.aspect = self
            .aspect
            .min(((w - 242.) / h).max(0.55) + self.mix[1] * 0.5);
    }

    #[cfg(test)]
    pub(super) fn star(&self, star: &Star) -> (Pos2, f32) {
        let (pos, z, _) = self.site(star);
        (pos, z)
    }

    pub(super) fn site(&self, star: &Star) -> (Pos2, f32, bool) {
        let [g, b, t] = self.mix;
        let (a, p, d) = (star.galaxy, star.anatomy, star.timeline);
        let other = (b + t).max(0.00001);
        let (base, z) = self.project(Vec3::new(
            (d.x * t * self.aspect + self.brain_x(p.x) * b) / other,
            (p.y * b + d.y * t) / other,
            (p.z * b + d.z * t) / other,
        ));
        if g == 0. {
            return (base, z, true);
        }
        let v = &self.disk;
        let dot = |axis: [f32; 4]| a.x * axis[0] + a.y * axis[1] + a.z * axis[2];
        let depth = dot(v.towards);
        let k = v.frame[2] / (1. - depth / v.center[3]);
        let screen = self.center + vec2(dot(v.right), dot(v.down)) * k;
        (
            base.lerp(screen, g),
            z * (1. - g) + depth * g,
            g < 0.8 || self.visible(screen, depth),
        )
    }

    pub(super) fn orbital_arc(&self, a: Vec3, b: Vec3, t: f32) -> Option<Pos2> {
        let v = &self.disk;
        let angle = a.z.atan2(a.x);
        let da = b.z.atan2(b.x) - angle;
        let (s, c) = (angle + t * da.sin().atan2(da.cos())).sin_cos();
        let r = a.x.hypot(a.z) * (1. - t) + b.x.hypot(b.z) * t;
        let h = a.y * (1. - t) + b.y * t;
        let dot = |u: [f32; 4]| r * (c * u[0] + s * u[2]) + h * u[1];
        let z = dot(v.towards);
        let d = vec2(dot(v.right), dot(v.down)) / (1. - z / v.center[3]);
        let (sr, cr) = 0.683_f32.sin_cos();
        let major = d.x * cr + d.y * sr;
        let minor = d.y * cr - d.x * sr;
        let width = 0.59 * v.towards[1].abs() + 0.102;
        if (major / 0.66).powi(2) + (minor / width).powi(2) < 1. {
            return None;
        }
        let pos = self.center + d * v.frame[2];
        self.visible(pos, z).then_some(pos)
    }

    // The picking ray must hit the memory before the central shadow or
    // opaque inner annulus. Same eye, semiaxes and depth bias as the shader.
    pub(super) fn visible(&self, screen: Pos2, z: f32) -> bool {
        let v = &self.disk;
        let uv = (screen - self.center) / v.frame[2];
        let eye: [f32; 3] = std::array::from_fn(|i| v.towards[i] * v.center[3]);
        let ray: [f32; 3] = std::array::from_fn(|i| v.right[i] * uv.x + v.down[i] * uv.y - eye[i]);
        let t = 1. - z / v.center[3];
        let at = |i: usize, s: f32| eye[i] + ray[i] * s;
        let scale: [f32; 3] = [0.28, 0.137, 0.28];
        let dot =
            |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| a[i] * b[i] / scale[i].powi(2)).sum::<f32>();
        let hit = (-dot(eye, ray) / dot(ray, ray)).clamp(0., t);
        if (0..3).map(|i| (at(i, hit) / scale[i]).powi(2)).sum::<f32>() < 1. {
            return false;
        }
        let plane = -eye[1] / ray[1];
        let r = at(0, plane).hypot(at(2, plane));
        !(plane > 0.
            && plane + 0.044 / (v.center[3].hypot(uv.length())) < t
            && r > 0.29
            && r < 0.58)
    }

    fn brain_x(&self, x: f32) -> f32 {
        x * self.aspect.min(1.06)
    }

    #[cfg(test)]
    pub(super) fn nerve(&self, pos: Vec3) -> Pos2 {
        let mut p = model_position(pos);
        p.x = self.brain_x(p.x);
        self.project(p).0
    }

    fn project(&self, p: Vec3) -> (Pos2, f32) {
        let (sy, cy) = self.yaw;
        let (sx, cx) = self.pitch;
        let x = p.x * cy + p.z * sy;
        let z = p.z * cy - p.x * sy;
        let depth = z * cx + p.y * sx;
        // Keep adjacent time layers readable by reducing perspective near Timeline.
        let k = self.scale / (1. - depth * (0.185 - 0.035 * self.mix[2])).max(0.48);
        let v = vec2(x, p.y * cx - z * sx);
        if self.growth >= 1. {
            return (self.center + v * k, depth);
        }
        // Start near the trunk. The canopy and then the ends of the roots unfurl.
        let delay = (0.16 + v.y * 0.12 + v.x.abs() * 0.18).clamp(0., 0.42);
        let f = ((self.growth - delay) / (1. - delay)).clamp(0., 1.);
        let ease = 1. - (1. - f).powi(3);
        let spread = vec2(v.x * (0.09 + 0.91 * ease), v.y * (0.2 + 0.8 * ease));
        (self.center + spread * k, depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_drag_in_one_frame_pans_and_shift_drag_orbits() {
        let ctx = egui::Context::default();
        let mut camera = Camera::default();
        let mut draw = |input| {
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let r = ui.allocate_rect(
                        ui.available_rect_before_wrap(),
                        egui::Sense::click_and_drag(),
                    );
                    camera.interact(&r);
                });
            });
        };
        draw(egui::RawInput::default());
        for shift in [false, true] {
            let button = |pressed, pos| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers {
                    shift,
                    ..Default::default()
                },
            };
            let start = egui::pos2(100., 90.);
            let end = start + vec2(50., 25.);
            draw(egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(start),
                    button(true, start),
                    egui::Event::PointerMoved(end),
                    button(false, end),
                ],
                ..Default::default()
            });
        }
        assert_eq!(camera.pan, vec2(50., 25.));
        assert!(camera.yaw > 0.3 && camera.pitch < -0.1);
        assert!(camera.drag.is_none());
    }

    #[test]
    fn interrupted_morph_is_continuous_and_reduced_motion_settles() {
        let mut morph = Morph::default();
        assert_eq!(morph.tick(1., Form::Galaxy, true), [1., 0., 0.]);
        morph.tick(2., Form::Brain, true);
        assert_eq!(morph.tick(2.375, Form::Timeline, true), [0.5, 0.5, 0.]);
        assert_eq!(morph.tick(2.75, Form::Timeline, true), [0.25, 0.25, 0.5]);
        assert_eq!(morph.tick(2.76, Form::Timeline, false), [0., 0., 1.]);
        assert!(!morph.moving(2.76));
        assert_eq!(morph.tick(2.8, Form::Galaxy, false), [1., 0., 0.]);
        assert!(!morph.moving(2.8));
    }
}
