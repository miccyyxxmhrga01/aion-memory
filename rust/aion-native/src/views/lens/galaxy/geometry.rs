//! Compute layouts once. Time travel changes visibility, never a star's position in its layer.
use super::{Form, Star};
use crate::sculpture::Vec3;
use chrono::NaiveDate;
use eframe::egui::{self, vec2, Pos2, Rect, Vec2};
use std::collections::BTreeMap;

const GOLDEN_ANGLE: f32 = 2.399_963;

pub(super) fn model_position(p: Vec3) -> Vec3 {
    // The same transform is used on every sample of every anatomical route and its endpoints.
    // Give the cortex most of the height and leave the peripheral nerves visible below it.
    let crown = ((-p.y - 103.) / 86.).clamp(0., 1.);
    let y = 194. + (p.y + 125.) * if p.y < -125. { 2.13 } else { 0.4 };
    Vec3::new(
        (p.x * (1.08 + 1.14 * crown) + 62. * crown) / 462.,
        y / 462.,
        p.z * (1. + 0.65 * crown) / 462.,
    )
}

/// Stable phyllotaxis with a different plane, spread and depth for each domain.
pub(super) fn orbit(group: usize, groups: usize, rank: usize, count: usize, seed: u32) -> Vec3 {
    let turn = GOLDEN_ANGLE * group as f32 - 0.73;
    let n = groups as f32;
    let distance = if groups == 1 {
        0.
    } else {
        ((group as f32 + 0.38) / n).sqrt()
    };
    let (s, c) = turn.sin_cos();
    let center = Vec3::new(c * distance, s * distance, (turn * 1.7).sin() * 0.31);
    if count == 1 {
        return center;
    }
    let jitter = (seed % 997) as f32 / 997. - 0.5;
    let r = 0.84 / n.sqrt() * ((rank as f32 + 0.18) / count as f32).sqrt();
    let theta = turn + GOLDEN_ANGLE * rank as f32 + jitter * 0.55;
    let (v, u) = theta.sin_cos();
    let (tilt, cos) = (0.71 * (turn * 2.6).cos()).sin_cos();
    Vec3::new(
        center.x + r * (cos * u - tilt * v * 0.82),
        center.y + r * (tilt * u + cos * v * 0.82),
        center.z + r * (0.55 * v + jitter * 0.81),
    )
}

/// Fit actual occupied space instead of the theoretical radii of empty cluster margins.
pub(super) fn fit_galaxies(stars: &mut [Star]) {
    if stars.is_empty() {
        return;
    }
    let mut low = Vec2::splat(f32::INFINITY);
    let mut high = -low;
    for star in stars.iter() {
        let xy = vec2(star.galaxy.x, star.galaxy.y);
        low = low.min(xy);
        high = high.max(xy);
    }
    let mid = (low + high) * 0.5;
    let span = (high - low).max(Vec2::splat(1.2));
    for star in stars {
        let p = &mut star.galaxy;
        p.x = (p.x - mid.x) * 1.77 / span.x;
        p.y = (p.y - mid.y) * 1.68 / span.y;
    }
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
            stars[i].timeline = Vec3::new(0.08 + 0.76 * r * c, level + slope * z, 0.56 * z);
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
    pitch: f32,
    log_zoom: f32,
    pan: Vec2,
}

impl Camera {
    pub(super) fn interact(&mut self, response: &egui::Response) {
        let (shift, wheel, pinch) = response
            .ctx
            .input(|i| (i.modifiers.shift, i.smooth_scroll_delta.y, i.zoom_delta()));
        if response.dragged() {
            let delta = response.drag_delta();
            if shift || response.dragged_by(egui::PointerButton::Secondary) {
                self.pan += delta;
            } else {
                self.yaw += delta.x * 0.007;
                self.pitch = (self.pitch - delta.y * 0.006).clamp(-1.5, 1.5);
            }
        }
        if let Some(pos) = response.hover_pos() {
            let old = self.log_zoom;
            self.log_zoom = (old + wheel * 0.004 + pinch.ln()).clamp(-0.6, 2.1);
            self.pan +=
                (pos - response.rect.center() - self.pan) * (1. - (self.log_zoom - old).exp());
        }
        if response.double_clicked() {
            *self = Self::default();
        }
    }
}

pub(super) struct Projection {
    pub mix: [f32; 3],
    pub center: Pos2,
    yaw: (f32, f32),
    pitch: (f32, f32),
    scale: f32,
    aspect: f32,
}

impl Projection {
    pub(super) fn new(cam: &Camera, view: Rect, mix: [f32; 3]) -> Self {
        Self {
            mix,
            center: view.center() + cam.pan,
            yaw: cam.yaw.sin_cos(),
            pitch: cam.pitch.sin_cos(),
            scale: 0.5 * view.width().min(view.height()) * cam.log_zoom.exp(),
            aspect: (view.width() / view.height()).clamp(1., 1.78),
        }
    }

    pub(super) fn star(&self, star: &Star) -> (Pos2, f32) {
        let [g, b, t] = self.mix;
        let (a, p, d) = (star.galaxy, star.anatomy, star.timeline);
        self.project(Vec3::new(
            (a.x * g + d.x * t) * self.aspect + self.brain_x(p.x) * b,
            a.y * g + p.y * b + d.y * t,
            a.z * g + p.z * b + d.z * t,
        ))
    }

    fn brain_x(&self, x: f32) -> f32 {
        x * self.aspect.min(1.33)
    }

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
        let k = self.scale / (1. - depth * (0.185 - 0.15 * self.mix[2])).max(0.48);
        (self.center + vec2(x, p.y * cx - z * sx) * k, depth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
