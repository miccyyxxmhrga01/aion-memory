//! Projected 3D memory graph. Membership follows the same selection as the lens.
mod geometry;
mod paint;
#[cfg(test)]
mod tests;

use crate::{
    nerve_routes::Bundle,
    sculpture::{PlacedNode, Vec3},
    theme::ThemePalette,
};
use aion_core::{
    lens::{Index, DOMAINS},
    VaultSnapshot,
};
use chrono::NaiveDate;
use eframe::egui::{self, Color32, Pos2, Rect, Ui};
use geometry::{Camera, Morph, Projection};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::Duration;

fn hash(s: &str) -> u32 {
    s.bytes()
        .fold(2166136261, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}
pub fn color(domain: &str) -> Color32 {
    let rgb = match DOMAINS.iter().position(|d| *d == domain) {
        Some(0) => [255, 116, 201],
        Some(1) => [94, 155, 255],
        Some(2) => [255, 73, 43],
        Some(3) => [186, 137, 255],
        Some(4) => [95, 239, 159],
        Some(5) => [255, 153, 83],
        Some(6) => [28, 229, 246],
        Some(7) => [255, 236, 35],
        Some(8) => [169, 255, 42],
        Some(9) => [255, 45, 92],
        // The fallback hue hash puts Claude and Antigravity two degrees apart.
        _ if domain == "Codex" => [105, 202, 255],
        _ if domain == "Claude" => [255, 159, 106],
        _ if domain == "Antigravity" => [190, 150, 255],
        _ if domain == "ChatGPT" => [99, 237, 173],
        _ if domain == "Gemini" => [255, 125, 184],
        _ if domain == "Local" => [200, 216, 242],
        _ if domain == "Unclassified" => [147, 164, 182],
        _ => {
            return egui::ecolor::Hsva::new((hash(domain) % 360) as f32 / 360., 0.59, 1., 1.).into()
        }
    };
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug)]
pub(super) enum Form {
    Galaxy,
    #[default]
    Brain,
    Timeline,
}

pub(super) struct Star {
    pub path: String,
    pub title: String,
    group: usize,
    tint: Color32,
    galaxy: Vec3,
    anatomy: Vec3,
    timeline: Vec3,
    day: Option<NaiveDate>,
    layer: usize,
    #[cfg(test)]
    branch: Vec<usize>,
}

pub(super) struct Scene {
    stars: Vec<Star>,
    links: Vec<(usize, usize)>,
    neighbors: Vec<Vec<usize>>,
    groups: Vec<String>,
    dates: Vec<String>,
    camera: Camera,
    pub brain: crate::sculpture::CortexState,
    brain_sites: Vec<PlacedNode>,
    drag_start: Option<Pos2>,
    last_form: Option<Form>,
    reveal: f64,
    morph: Morph,
    opened: Option<f64>,
    pulse: f32,
    orbit_time: f32,
    halo: Option<egui::TextureHandle>,
    pub routes: Option<Bundle>,
    pub list_hover: Option<String>,
    pub form: Form,
    pub rotate: bool,
    pub speed: f32,
    pub labels: bool,
    pub threads: bool,
    pub glow: bool,
    pub home: bool,
    pub reduced: bool,
    pub by_assistant: bool,
    pub spotlight: Option<BTreeSet<String>>,
    pub visible: Option<BTreeSet<String>>,
    pub activity: BTreeSet<String>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            stars: Vec::new(),
            links: Vec::new(),
            neighbors: Vec::new(),
            groups: Vec::new(),
            dates: Vec::new(),
            camera: Camera::default(),
            brain: Default::default(),
            brain_sites: Vec::new(),
            drag_start: None,
            last_form: None,
            reveal: 0.,
            morph: Morph::default(),
            opened: None,
            pulse: 1.,
            orbit_time: 0.,
            halo: None,
            routes: None,
            list_hover: None,
            form: Form::Brain,
            rotate: true,
            speed: 1.,
            labels: false,
            threads: true,
            glow: true,
            home: false,
            reduced: false,
            by_assistant: false,
            spotlight: None,
            visible: None,
            activity: BTreeSet::new(),
        }
    }
}

#[derive(Default)]
pub(super) struct Pick {
    pub hovered: Option<String>,
    pub clicked: Option<String>,
}

struct Point {
    pos: Pos2,
    depth: f32,
    present: bool,
    active: bool,
    drawn: bool,
    hot: bool,
}

impl Scene {
    pub fn zoom(&mut self, factor: f32) {
        if self.form == Form::Brain {
            self.brain.zoom = (self.brain.zoom * factor).clamp(0.75, 4.);
        } else {
            self.camera.zoom(factor);
        }
    }
    pub fn turn(&mut self, delta: f32) {
        self.camera.rotate_step(delta);
    }
    pub fn reset(&mut self) {
        self.camera = Camera::default();
        self.brain.reset();
        self.drag_start = None;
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
        self.groups.clear();
        self.list_hover = None;
        let sites: HashMap<_, _> = placed
            .iter()
            .filter(|p| !p.is_source)
            .map(|p| (p.path.as_str(), p))
            .collect();
        let mut groups: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for &id in ids {
            let e = &ix.entries[id];
            let name = if self.by_assistant {
                e.note.assistant.as_deref().unwrap_or("Local")
            } else {
                domain.unwrap_or(&e.domains[0])
            };
            groups.entry(name).or_default().push(e);
        }
        let count = groups.len();
        let mut indices = HashMap::new();
        let mut bands: Vec<_> = groups.into_iter().collect();
        bands.sort_by_key(|(name, _)| match *name {
            "Lessons" => 0,
            "Workflows" => 1,
            "Codebase" => 2,
            "Backend" => 3,
            "UI & design" => 4,
            "Preferences" => 5,
            "Projects" => 7,
            "Decisions" => 8,
            "Rules" => 9,
            "Sessions" => 10,
            _ => 6,
        });
        for (group, (name, mut members)) in bands.into_iter().enumerate() {
            members.sort_by_key(|e| hash(&e.note.metadata.id));
            self.groups.push(name.into());
            let tint = color(name);
            let n = members.len();
            for (rank, entry) in members.into_iter().enumerate() {
                let note = &entry.note;
                let site = sites.get(note.path.as_str()).copied();
                let galaxy = geometry::orbit(group, count, rank, n, hash(&note.metadata.id));
                indices.insert(note.path.as_str(), self.stars.len());
                self.stars.push(Star {
                    path: note.path.clone(),
                    title: note.display_title.clone(),
                    group,
                    tint,
                    galaxy,
                    anatomy: site
                        .map(|n| geometry::model_position(n.tip))
                        .unwrap_or(galaxy),
                    timeline: Vec3::default(),
                    day: entry.created.or(entry.updated),
                    layer: 0,
                    #[cfg(test)]
                    branch: site
                        .zip(self.routes.as_ref())
                        .map(|(n, r)| r.branch(n.thread_idx, n.tip))
                        .unwrap_or_default(),
                });
            }
        }

        self.dates = geometry::time_layers(&mut self.stars, true);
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
        // Keep the real 0.3.0 placement and color of every in-scope node.
        self.brain_sites = placed
            .iter()
            .filter(|n| !n.is_source && indices.contains_key(n.path.as_str()))
            .cloned()
            .collect();
        self.brain.hovered_node = None;
        self.brain.held_node = None;
        self.drag_start = None;
        self.links = links.into_iter().collect();
        self.neighbors = vec![Vec::new(); self.stars.len()];
        for &(a, b) in &self.links {
            self.neighbors[a].push(b);
            self.neighbors[b].push(a);
        }
    }

    /// Refit the date layers only on range, scope or layout changes.
    /// Scrubbing then reveals stars without moving their landing sites.
    pub fn sync_history(&mut self, travel: &super::travel::Travel, traveling: bool) {
        for star in &mut self.stars {
            star.day = travel.layer_day(&star.path, traveling);
        }
        self.dates = geometry::time_layers(&mut self.stars, !traveling);
    }

    fn active(&self, path: &str) -> bool {
        self.visible.as_ref().is_none_or(|set| set.contains(path))
            && self.spotlight.as_ref().is_none_or(|set| set.contains(path))
    }

    // The caller uses the full in-scope graph to construct a new focus selection.
    pub fn neighbors_of(&self, path: &str) -> Vec<&Star> {
        let Some(i) = self.stars.iter().position(|s| s.path == path) else {
            return Vec::new();
        };
        self.neighbors[i]
            .iter()
            .map(|&id| &self.stars[id])
            .collect()
    }

    pub fn related(&self, path: &str) -> Vec<&Star> {
        if !self.active(path) {
            return Vec::new();
        }
        self.neighbors_of(path)
            .into_iter()
            .filter(|s| self.active(&s.path))
            .collect()
    }

    fn project(&self, camera: &Projection, view: Rect, selected: Option<&str>) -> Vec<Point> {
        let mut points: Vec<_> = self
            .stars
            .iter()
            .map(|star| {
                let present = self
                    .visible
                    .as_ref()
                    .is_none_or(|set| set.contains(&star.path));
                let active = present
                    && self
                        .spotlight
                        .as_ref()
                        .is_none_or(|set| set.contains(&star.path));
                let (pos, depth, exposed) = camera.site(star);
                Point {
                    pos,
                    depth,
                    present,
                    active,
                    drawn: present && exposed && view.contains(pos),
                    hot: false,
                }
            })
            .collect();
        // A dimmed star must never occlude a cited memory in the same screen cell.
        if points.len() > 500 {
            let mut order: Vec<_> = (0..points.len()).collect();
            order.sort_unstable_by(|&a, &b| points[b].depth.total_cmp(&points[a].depth));
            let mut cells = HashSet::new();
            for active in [true, false] {
                for &i in &order {
                    let point = &mut points[i];
                    if point.drawn && point.active == active {
                        let cell = ((point.pos.x / 5.) as i32, (point.pos.y / 5.) as i32);
                        point.drawn = cells.insert(cell) || selected == Some(&self.stars[i].path);
                    }
                }
            }
        }
        points
    }

    fn pick(points: &[Point], pos: Pos2) -> Option<usize> {
        points
            .iter()
            .enumerate()
            .filter(|(_, p)| p.drawn && p.active)
            .map(|(i, p)| (i, pos.distance_sq(p.pos), p.depth))
            .filter(|(_, d, _)| *d <= 169.)
            .min_by(|a, b| a.1.total_cmp(&b.1).then(b.2.total_cmp(&a.2)))
            .map(|(i, _, _)| i)
    }

    fn draw_brain(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        selected: Option<&str>,
        paused: bool,
        pal: &ThemePalette,
    ) -> Pick {
        use crate::views::home::{brain_view, BrainViewport, HomeAction};
        let target = self.list_hover.as_deref().or(selected);
        let scoped;
        let sites = if self.visible.is_some() || self.spotlight.is_some() || !self.threads {
            scoped = self
                .brain_sites
                .iter()
                .filter(|n| self.active(&n.path))
                .cloned()
                .map(|mut node| {
                    if !self.threads {
                        node.links.clear();
                    }
                    node
                })
                .collect::<Vec<_>>();
            &scoped
        } else {
            &self.brain_sites
        };
        let state = &mut self.brain;
        state.highlighted_paths.clear();
        if let Some(path) = target {
            state.highlighted_paths.insert(path.to_owned());
        }
        let saved_pause = state.paused;
        state.paused |= self.reduced || !self.rotate || paused;
        let (dt, focused) = ui.input(|i| (i.unstable_dt.min(0.08), i.focused));
        if focused && !paused {
            state.step(dt * self.speed);
        }
        if self.home {
            crate::theme::star_field(&ui.painter_at(rect), rect, pal, state.yaw, state.pitch);
        }
        let gutter = if self.home {
            rect.right() - super::canvas::mode_card(rect).left() + 12.
        } else {
            0.
        };
        let action = brain_view(
            ui,
            BrainViewport::new(rect, gutter),
            pal,
            sites,
            state,
            &mut self.drag_start,
            paused || !ui.is_enabled(),
            !self.home,
        );
        let hovered = state
            .hovered_node
            .and_then(|i| sites.get(i))
            .map(|n| n.path.clone());
        if focused && !paused && !state.paused {
            if state.is_settling() {
                ui.ctx().request_repaint();
            } else if hovered.is_none() {
                ui.ctx().request_repaint_after(Duration::from_millis(25));
            }
        }
        state.paused = saved_pause;
        Pick {
            hovered,
            clicked: match action {
                Some(HomeAction::OpenNote(p)) => Some(p),
                _ => None,
            },
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        selected: Option<&str>,
        paused: bool,
        pal: &ThemePalette,
    ) -> Pick {
        if !rect.is_positive() || (self.form != Form::Brain && self.stars.is_empty()) {
            return Pick::default();
        }
        let now = ui.input(|i| i.time);
        // The two renderers never draw over each other. Dissolve through
        // black across the native cortex boundary, morph the other two views.
        if self.last_form != Some(self.form) {
            if self.last_form == Some(Form::Brain) || self.form == Form::Brain {
                self.morph = Morph::default();
                self.reveal = now;
                self.opened = Some(now - 1.);
            }
            self.last_form = Some(self.form);
        }
        let fade = if self.reduced || paused {
            0.
        } else {
            (1. - (now - self.reveal) / 0.44).clamp(0., 1.) as f32
        };
        let dissolve = |ui: &Ui| {
            if fade > 0. {
                ui.painter_at(rect).rect_filled(
                    rect,
                    0.,
                    Color32::from_black_alpha((255. * fade * fade) as u8),
                );
                ui.ctx().request_repaint();
            }
        };
        if self.form == Form::Brain {
            let pick = self.draw_brain(ui, rect, selected, paused, pal);
            dissolve(ui);
            return pick;
        }
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true,
            "Memory graph. Ctrl+K searches memories. Drag to orbit in Galaxies and Timeline. Shift-drag to pan. Scroll to zoom."));
        self.camera.orbit_drag = true;
        let dragged = self.camera.interact(&response);
        let (now, dt, focused) = ui.input(|i| (i.time, i.unstable_dt, i.focused));
        let animate = !paused && !self.reduced && focused;
        let mix = self.morph.tick(now, self.form, animate);
        if self.morph.moving(now) {
            ui.ctx().request_repaint();
        }
        let mut camera = Projection::new(&self.camera, rect, mix);
        if self.home {
            camera.clear_controls(rect);
        }
        let opened = *self.opened.get_or_insert(now);
        // Windows can deliver its first paint just before the focus event.
        // Permit only the initial reveal in that gap, never background rotation.
        if animate || (!focused && !self.reduced && now - opened < 0.88) {
            camera.growth = ((now - opened) / 0.88).clamp(0., 1.) as f32;
            if camera.growth < 1. {
                ui.ctx().request_repaint();
            }
        } else {
            self.opened = Some(now - 1.);
        }
        self.pulse = if animate && self.glow {
            ui.ctx().request_repaint_after(Duration::from_millis(310));
            1. + (now as f32 * 1.65).sin() * 0.055
        } else {
            1.
        };
        let target = self.list_hover.as_deref().or(selected);
        let mut points = self.project(&camera, rect, target);
        let nearest = response
            .hover_pos()
            .filter(|_| !response.dragged())
            .and_then(|pos| Self::pick(&points, pos));
        let focus = nearest.or_else(|| {
            target.and_then(|path| {
                self.stars
                    .iter()
                    .enumerate()
                    .position(|(i, s)| points[i].active && s.path == path)
            })
        });
        if let Some(i) = focus {
            points[i].hot = true;
            for &j in &self.neighbors[i] {
                points[j].hot = points[j].active;
            }
        }
        if animate
            && self.rotate
            && self.speed > 0.
            && !response.is_pointer_button_down_on()
            && nearest.is_none()
            && target.is_none()
            && self.list_hover.is_none()
            && points.iter().any(|p| p.present)
        {
            let delta = dt.min(0.08) * self.speed;
            self.orbit_time += delta * mix[0];
            self.camera.yaw = (self.camera.yaw + delta * (0.105 - 0.077 * mix[0]))
                .rem_euclid(std::f32::consts::TAU);
            ui.ctx().request_repaint();
        }
        let painter = ui.painter_at(rect);
        if mix[0] > 0.001 {
            camera.disk.frame[3] = self.orbit_time;
            camera.disk.center[0] = camera.center.x - rect.left();
            camera.disk.center[1] = camera.center.y - rect.top();
            camera.disk.paint(&painter, rect);
        }
        let frame = paint::Frame {
            painter: &painter,
            camera: &camera,
            points: &points,
            pal,
            focus,
            busy: response.dragged() || points.len() > 500,
        };
        if self.threads {
            frame.threads(self);
        }
        frame.stars(self);
        if self.form == Form::Timeline && (self.home || self.labels) {
            frame.labels(self);
        }
        if let Some(i) = nearest {
            let star = &self.stars[i];
            let count = self.neighbors[i]
                .iter()
                .filter(|&&j| points[j].active)
                .count();
            let group = match self.groups[star.group].as_str() {
                "Codebase" => "Codespace (Codebase)",
                name => name,
            };
            let day = &self.dates[star.layer];
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("{}\n{group} · {day} · {count} linked", star.title));
        } else if response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        dissolve(ui);
        let hovered = nearest.map(|i| self.stars[i].path.clone());
        Pick {
            clicked: if response.clicked() && !dragged {
                hovered.clone()
            } else {
                None
            },
            hovered,
        }
    }
}
