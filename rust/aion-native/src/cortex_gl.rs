use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use eframe::egui_glow;
use eframe::glow::{self, HasContext};

use crate::sculpture::{CortexState, PlacedNode, Region, Thread};

const LINE_VERT: &str = r#"#version 330 core
layout (location = 0) in vec2 a_pos;
layout (location = 1) in vec4 a_color;
layout (location = 2) in float a_side;

uniform vec2 u_half_size;
out vec4 v_color;
out float v_side;

void main() {
    vec2 ndc = vec2(a_pos.x / u_half_size.x, -a_pos.y / u_half_size.y);
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_color = a_color;
    v_side = a_side;
}
"#;

const LINE_FRAG: &str = r#"#version 330 core
in vec4 v_color;
in float v_side;
out vec4 frag_color;

void main() {
    float d = abs(v_side);
    float alpha = exp(-d * d * 2.6);
    frag_color = vec4(v_color.rgb, v_color.a * alpha);
}
"#;

const DOT_VERT: &str = r#"#version 330 core
layout (location = 0) in vec2 a_pos;
layout (location = 1) in vec4 a_color;
layout (location = 2) in vec2 a_uv;

uniform vec2 u_half_size;
out vec4 v_color;
out vec2 v_uv;

void main() {
    vec2 ndc = vec2(a_pos.x / u_half_size.x, -a_pos.y / u_half_size.y);
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_color = a_color;
    v_uv = a_uv;
}
"#;

const DOT_FRAG: &str = r#"#version 330 core
in vec4 v_color;
in vec2 v_uv;
out vec4 frag_color;

void main() {
    float r = length(v_uv);
    if (r > 1.0) discard;
    float glow = exp(-r * r * 3.8);
    frag_color = vec4(v_color.rgb, v_color.a * glow);
}
"#;

struct Star {
    x: f32,
    y: f32,
    z: f32,
    size: f32,
    alpha: f32,
    color: [f32; 3],
}

pub struct GlBrainRenderer {
    line_prog: glow::Program,
    line_vao: glow::VertexArray,
    line_vbo: glow::Buffer,
    line_half_loc: Option<glow::UniformLocation>,

    dot_prog: glow::Program,
    dot_vao: glow::VertexArray,
    dot_vbo: glow::Buffer,
    dot_half_loc: Option<glow::UniformLocation>,

    line_verts: Vec<f32>,
    dot_verts: Vec<f32>,
    stars: Vec<Star>,
}

// Each line vertex: x, y, r, g, b, a, side (7 floats)
// Each dot vertex:  x, y, r, g, b, a, u, v (8 floats)
impl GlBrainRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let line_prog = compile_program(gl, LINE_VERT, LINE_FRAG)?;
        let line_half_loc = gl.get_uniform_location(line_prog, "u_half_size");
        let line_vao = gl.create_vertex_array()?;
        let line_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(line_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(line_vbo));
        let line_stride = 7 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, line_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, line_stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, line_stride, 24);

        let dot_prog = compile_program(gl, DOT_VERT, DOT_FRAG)?;
        let dot_half_loc = gl.get_uniform_location(dot_prog, "u_half_size");
        let dot_vao = gl.create_vertex_array()?;
        let dot_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(dot_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(dot_vbo));
        let dot_stride = 8 * std::mem::size_of::<f32>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, dot_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, dot_stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, dot_stride, 24);

        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);

        // Deterministic faint background starfield echoing NeuralField.
        let mut seed: u64 = 9871;
        let mut next = || {
            seed = (seed * 16807) % 2147483647;
            seed as f32 / 2147483647.0
        };
        let mut stars = Vec::with_capacity(180);
        for i in 0..180 {
            let color = match i % 4 {
                0 => [0.40, 0.93, 0.96],
                1 => [0.42, 0.66, 1.00],
                2 => [0.78, 0.57, 1.00],
                _ => [0.85, 0.91, 1.00],
            };
            // Spherical 3D distribution for smooth parallax orbiting.
            let u = next() * 2.0 - 1.0;
            let theta = next() * std::f32::consts::TAU;
            let r = 0.65 + next() * 0.75;
            let s = (1.0 - u * u).max(0.0).sqrt();
            stars.push(Star {
                x: r * s * theta.cos(),
                y: r * u,
                z: r * s * theta.sin(),
                size: 1.5 + next() * 2.6,
                alpha: 0.16 + next() * 0.42,
                color,
            });
        }

        Ok(Self {
            line_prog,
            line_vao,
            line_vbo,
            line_half_loc,
            dot_prog,
            dot_vao,
            dot_vbo,
            dot_half_loc,
            line_verts: Vec::with_capacity(120_000),
            dot_verts: Vec::with_capacity(16_000),
            stars,
        })
    }

    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.line_prog);
        gl.delete_vertex_array(self.line_vao);
        gl.delete_buffer(self.line_vbo);
        gl.delete_program(self.dot_prog);
        gl.delete_vertex_array(self.dot_vao);
        gl.delete_buffer(self.dot_vbo);
    }

    #[inline]
    fn push_seg(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        half_w: f32,
        c: [f32; 3],
        a: f32,
    ) {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.01 {
            return;
        }
        let render_hw = half_w.max(0.95);
        let cov = (half_w / render_hw).min(1.0);
        let final_a = a * cov;
        let nx = (-dy / len) * render_hw;
        let ny = (dx / len) * render_hw;

        let p0x = x0 + nx;
        let p0y = y0 + ny;
        let p1x = x0 - nx;
        let p1y = y0 - ny;
        let p2x = x1 - nx;
        let p2y = y1 - ny;
        let p3x = x1 + nx;
        let p3y = y1 + ny;

        let [r, g, b] = c;
        self.line_verts.extend_from_slice(&[
            p0x, p0y, r, g, b, final_a, 1.0,
            p1x, p1y, r, g, b, final_a, -1.0,
            p2x, p2y, r, g, b, final_a, -1.0,
            p0x, p0y, r, g, b, final_a, 1.0,
            p2x, p2y, r, g, b, final_a, -1.0,
            p3x, p3y, r, g, b, final_a, 1.0,
        ]);
    }

    #[inline]
    fn push_dot(&mut self, x: f32, y: f32, radius: f32, c: [f32; 3], a: f32) {
        let [r, g, b] = c;
        let l = x - radius;
        let rr = x + radius;
        let t = y - radius;
        let bt = y + radius;
        self.dot_verts.extend_from_slice(&[
            l, t, r, g, b, a, -1.0, -1.0,
            rr, t, r, g, b, a, 1.0, -1.0,
            rr, bt, r, g, b, a, 1.0, 1.0,
            l, t, r, g, b, a, -1.0, -1.0,
            rr, bt, r, g, b, a, 1.0, 1.0,
            l, bt, r, g, b, a, -1.0, 1.0,
        ]);
    }

    #[inline]
    fn push_diamond(&mut self, x: f32, y: f32, radius: f32, c: [f32; 3], a: f32) {
        let [r, g, b] = c;
        let top = [x, y - radius];
        let right = [x + radius, y];
        let bot = [x, y + radius];
        let left = [x - radius, y];
        self.line_verts.extend_from_slice(&[
            top[0], top[1], r, g, b, a, 0.0,
            right[0], right[1], r, g, b, a, 0.0,
            bot[0], bot[1], r, g, b, a, 0.0,
            top[0], top[1], r, g, b, a, 0.0,
            bot[0], bot[1], r, g, b, a, 0.0,
            left[0], left[1], r, g, b, a, 0.0,
        ]);
    }

    #[inline]
    fn push_ring(&mut self, x: f32, y: f32, radius: f32, thickness: f32, c: [f32; 3], a: f32) {
        let segs = 16usize;
        for i in 0..segs {
            let a0 = i as f32 * std::f32::consts::TAU / segs as f32;
            let a1 = (i + 1) as f32 * std::f32::consts::TAU / segs as f32;
            self.push_seg(
                x + radius * a0.cos(),
                y + radius * a0.sin(),
                x + radius * a1.cos(),
                y + radius * a1.sin(),
                thickness,
                c,
                a,
            );
        }
    }

    pub unsafe fn paint(
        &mut self,
        gl: &glow::Context,
        width: f32,
        height: f32,
        threads: &[Thread],
        nodes: &[PlacedNode],
        state: &CortexState,
        active_threads: &BTreeSet<usize>,
        active_neighbors: &BTreeSet<usize>,
        map_glow_rgb: [f32; 3],
    ) {
        self.line_verts.clear();
        self.dot_verts.clear();

        let half_w = (width * 0.5).max(1.0);
        let half_h = (height * 0.5).max(1.0);
        let proj = state.projector(width, height);
        let palette = state.palette.colors();
        let thickness = (proj.unit * 0.72).clamp(0.4, 0.68) * state.zoom.sqrt().min(1.65);

        // Background radial aura behind the brain tinted by active interface theme.
        self.push_dot(0.0, -half_h * 0.24, half_w.max(half_h) * 0.95, map_glow_rgb, 0.78);

        // 3D parallax starfield rotating gently with camera orbit.
        let (heading, angle) = state.heading_pitch();
        let (sy, cy) = (heading * 0.45).sin_cos();
        let (sp, cp) = (angle * 0.45).sin_cos();
        let star_scale = half_w.max(half_h) * 1.15;
        for i in 0..self.stars.len() {
            let s = &self.stars[i];
            let rx = cy * s.x + sy * s.z;
            let rz = cy * s.z - sy * s.x;
            let ry = cp * s.y - sp * rz;
            let rz2 = sp * s.y + cp * rz;
            let persp = 2.4 / (2.6 - rz2).max(0.6);
            let depth_fade = ((rz2 + 1.2) / 2.4).clamp(0.22, 1.0);
            let px = rx * star_scale * persp;
            let py = ry * star_scale * persp;
            if px.abs() <= half_w + 16.0 && py.abs() <= half_h + 16.0 {
                let sz = s.size * persp.clamp(0.65, 1.65);
                let col = s.color;
                let a = s.alpha * depth_fade;
                self.push_dot(px, py, sz, col, a);
            }
        }

        // Draw anatomical threads & silky quadratically smoothed woven fibers with per-segment 3D depth.
        for (ti, thread) in threads.iter().enumerate() {
            let pts = &thread.points;
            if pts.len() < 2 {
                continue;
            }
            let lit = active_threads.contains(&ti);
            let nerve = thread.region == Region::Nerve;
            let cord = thread.region == Region::Spine;
            let color = palette[thread.color];

            let mut depth_sum = 0.0_f32;
            let mut projected_pts = Vec::with_capacity(pts.len());
            for p in pts {
                let cur = proj.project(*p);
                depth_sum += cur.z;
                projected_pts.push(cur);
            }
            let facing = (0.52 + depth_sum / pts.len() as f32 / 352.0).clamp(0.0, 1.0);
            let intensity = if nerve {
                0.30 + 0.52 * facing
            } else {
                0.26 + 0.70 * facing
            };
            let base_core_a = if lit { 1.0 } else { intensity.min(1.0) };
            let base_core_w = thickness * thread.weight * if lit { 1.55 } else { 1.0 } * 1.65;

            for w in projected_pts.windows(2) {
                let z_mid = (w[0].z + w[1].z) * 0.5;
                let seg_depth = ((z_mid + 240.0) / 480.0).clamp(0.20, 1.0);
                let core_w = base_core_w * (0.76 + 0.42 * seg_depth);
                let aura_w = core_w * 3.6;
                let seg_a = base_core_a * (0.40 + 0.72 * seg_depth);
                self.push_seg(w[0].x, w[0].y, w[1].x, w[1].y, aura_w, color, seg_a * 0.16);
                self.push_seg(w[0].x, w[0].y, w[1].x, w[1].y, core_w, color, seg_a * 0.95);
            }

            // Fine woven fibers with midpoint quadratic Bezier smoothing (2 sub-steps per span).
            let base_fw = thickness * if nerve { 0.58 } else if cord { 0.66 } else { 0.76 } * 1.38;
            let base_fa = (if lit { 0.95 } else { intensity })
                * if nerve { 0.64 } else if cord { 0.74 } else { 0.84 }
                * 0.70;
            for fiber in &thread.fibers {
                if fiber.len() < 2 {
                    continue;
                }
                if fiber.len() == 2 {
                    let p0 = proj.project(fiber[0]);
                    let p1 = proj.project(fiber[1]);
                    let seg_depth = (((p0.z + p1.z) * 0.5 + 240.0) / 480.0).clamp(0.20, 1.0);
                    let fw = base_fw * (0.78 + 0.36 * seg_depth);
                    self.push_seg(p0.x, p0.y, p1.x, p1.y, fw, color, base_fa * (0.36 + 0.74 * seg_depth));
                    continue;
                }
                let p0 = proj.project(fiber[0]);
                let mut cur_x = p0.x;
                let mut cur_y = p0.y;
                let mut cur_z = p0.z;
                for i in 1..fiber.len() - 1 {
                    let ctrl = proj.project(fiber[i]);
                    let next = proj.project(fiber[i + 1]);
                    let end_x = (ctrl.x + next.x) * 0.5;
                    let end_y = (ctrl.y + next.y) * 0.5;
                    let end_z = (ctrl.z + next.z) * 0.5;
                    // Midpoint quadratic Bezier at t = 0.5 and t = 1.0
                    let mx = 0.25 * cur_x + 0.5 * ctrl.x + 0.25 * end_x;
                    let my = 0.25 * cur_y + 0.5 * ctrl.y + 0.25 * end_y;
                    let mz = 0.25 * cur_z + 0.5 * ctrl.z + 0.25 * end_z;
                    let d1 = (((cur_z + mz) * 0.5 + 240.0) / 480.0).clamp(0.20, 1.0);
                    let d2 = (((mz + end_z) * 0.5 + 240.0) / 480.0).clamp(0.20, 1.0);
                    self.push_seg(cur_x, cur_y, mx, my, base_fw * (0.78 + 0.36 * d1), color, base_fa * (0.36 + 0.74 * d1));
                    self.push_seg(mx, my, end_x, end_y, base_fw * (0.78 + 0.36 * d2), color, base_fa * (0.36 + 0.74 * d2));
                    cur_x = end_x;
                    cur_y = end_y;
                    cur_z = end_z;
                }
                let last = proj.project(fiber[fiber.len() - 1]);
                let dl = (((cur_z + last.z) * 0.5 + 240.0) / 480.0).clamp(0.20, 1.0);
                self.push_seg(cur_x, cur_y, last.x, last.y, base_fw * (0.78 + 0.36 * dl), color, base_fa * (0.36 + 0.74 * dl));
            }

            // Tiny strand junction glints shaded by depth.
            let glint_r = (proj.unit * 2.1 * state.zoom.sqrt()).clamp(1.3, 3.4);
            let mut i = 0;
            while i < projected_pts.len() {
                let pt = projected_pts[i];
                let gd = ((pt.z + 240.0) / 480.0).clamp(0.20, 1.0);
                let glint_a = (intensity * if nerve { 1.65 } else { 1.25 }).min(1.0) * (0.38 + 0.65 * gd) * 0.72;
                self.push_dot(pt.x, pt.y, glint_r * (0.82 + 0.32 * gd), color, glint_a);
                i += 7;
            }
        }

        // Draw curved link arcs & traveling light pulse for the hovered node's direct neighbors.
        if let Some(hi) = state.hovered_node {
            if let Some(src) = nodes.get(hi) {
                let s = proj.project(src.tip);
                let pulse_t = if state.paused {
                    0.5
                } else {
                    (state.time * 0.8) % 1.0
                };
                for &ni in active_neighbors {
                    if ni == hi {
                        continue;
                    }
                    if let Some(dst) = nodes.get(ni) {
                        let d = proj.project(dst.tip);
                        let mx = (s.x + d.x) * 0.5;
                        let my = (s.y + d.y) * 0.5 - (s.x - d.x).hypot(s.y - d.y) * 0.14;
                        let col = [0.40, 0.93, 0.96];
                        let mut px = s.x;
                        let mut py = s.y;
                        for step in 1..=14 {
                            let t = step as f32 / 14.0;
                            let it = 1.0 - t;
                            let x = it * it * s.x + 2.0 * it * t * mx + t * t * d.x;
                            let y = it * it * s.y + 2.0 * it * t * my + t * t * d.y;
                            self.push_seg(px, py, x, y, 2.8, col, 0.36);
                            self.push_seg(px, py, x, y, 0.95, [0.85, 0.97, 1.0], 0.88);
                            px = x;
                            py = y;
                        }
                        if !state.paused {
                            let it = 1.0 - pulse_t;
                            let sx = it * it * s.x + 2.0 * it * pulse_t * mx + pulse_t * pulse_t * d.x;
                            let sy = it * it * s.y + 2.0 * it * pulse_t * my + pulse_t * pulse_t * d.y;
                            self.push_dot(sx, sy, 9.0, [0.35, 0.88, 1.0], 0.72);
                            self.push_dot(sx, sy, 3.6, [1.0, 1.0, 1.0], 1.0);
                        }
                    }
                }
            }
        }

        // Draw memory markers (halo + bright white core).
        let has_filter = !state.highlighted_paths.is_empty();
        for (idx, node) in nodes.iter().enumerate() {
            let sp = proj.project(node.tip);
            let is_hovered = state.hovered_node == Some(idx);
            let is_linked = active_neighbors.contains(&idx);
            let is_match = state.highlighted_paths.contains(&node.path);
            let is_far = sp.z < -20.0;
            let color = palette[node.color_idx % palette.len()];

            let dim = if has_filter && !is_match && !is_hovered {
                0.28
            } else if is_far && !is_hovered && !is_linked && !is_match {
                0.55
            } else {
                1.0
            };
            let base_r = if is_hovered || is_match {
                15.0
            } else if is_linked {
                11.5
            } else {
                8.5
            };
            self.push_dot(sp.x, sp.y, base_r * 1.4, color, 0.52 * dim);
            self.push_dot(sp.x, sp.y, base_r * 0.58, [1.0, 1.0, 1.0], 0.96 * dim);
        }

        // Upload & render with additive blending.
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);

        // Dots first (includes subtle background aura + stars).
        if !self.dot_verts.is_empty() {
            gl.use_program(Some(self.dot_prog));
            if let Some(loc) = self.dot_half_loc {
                gl.uniform_2_f32(Some(&loc), half_w, half_h);
            }
            gl.bind_vertex_array(Some(self.dot_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.dot_vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                as_bytes(&self.dot_verts),
                glow::STREAM_DRAW,
            );
            let count = (self.dot_verts.len() / 8) as i32;
            gl.draw_arrays(glow::TRIANGLES, 0, count);
        }

        // Line ribbons on top, plus re-draw bright white cores over ribbons.
        if !self.line_verts.is_empty() {
            gl.use_program(Some(self.line_prog));
            if let Some(loc) = self.line_half_loc {
                gl.uniform_2_f32(Some(&loc), half_w, half_h);
            }
            gl.bind_vertex_array(Some(self.line_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.line_vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                as_bytes(&self.line_verts),
                glow::STREAM_DRAW,
            );
            let count = (self.line_verts.len() / 7) as i32;
            gl.draw_arrays(glow::TRIANGLES, 0, count);
        }

        // Re-stamp crisp memory marker cores & diamonds + pulsing outer rings above ribbons.
        self.dot_verts.clear();
        self.line_verts.clear();
        for (idx, node) in nodes.iter().enumerate() {
            let sp = proj.project(node.tip);
            let is_hovered = state.hovered_node == Some(idx);
            let is_linked = active_neighbors.contains(&idx);
            let is_match = state.highlighted_paths.contains(&node.path);
            let dim = if has_filter && !is_match && !is_hovered {
                0.32
            } else {
                1.0
            };
            let color = palette[node.color_idx % palette.len()];
            let r = if is_hovered || is_match {
                5.4
            } else if is_linked {
                4.3
            } else {
                3.2
            };
            let pulse = if state.paused {
                1.0
            } else {
                0.88 + 0.25 * ((state.time * 1.9 + node.pulse_phase).sin() * 0.5 + 0.5)
            };
            if node.is_source {
                self.push_dot(sp.x, sp.y, r * 3.0, color, 0.36 * dim);
                self.push_diamond(sp.x, sp.y, r * 1.55, color, 0.92 * dim);
                self.push_diamond(sp.x, sp.y, r * 0.85, [1.0, 1.0, 1.0], 0.98 * dim);
            } else {
                self.push_dot(sp.x, sp.y, r * 2.8, color, 0.42 * dim);
                self.push_dot(sp.x, sp.y, r, [1.0, 1.0, 1.0], 0.98 * dim);
                let ring_col = if is_hovered {
                    [1.0, 1.0, 1.0]
                } else if is_linked {
                    [0.72, 0.98, 1.0]
                } else {
                    color
                };
                let ring_a = if is_hovered || is_linked { 0.85 } else { 0.38 } * dim;
                self.push_ring(
                    sp.x,
                    sp.y,
                    r * 1.95 * pulse * if is_hovered { 1.25 } else { 1.0 },
                    if is_hovered { 1.1 } else { 0.75 },
                    ring_col,
                    ring_a,
                );
            }
        }
        if !self.line_verts.is_empty() {
            gl.use_program(Some(self.line_prog));
            if let Some(loc) = self.line_half_loc {
                gl.uniform_2_f32(Some(&loc), half_w, half_h);
            }
            gl.bind_vertex_array(Some(self.line_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.line_vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                as_bytes(&self.line_verts),
                glow::STREAM_DRAW,
            );
            let count = (self.line_verts.len() / 7) as i32;
            gl.draw_arrays(glow::TRIANGLES, 0, count);
        }
        if !self.dot_verts.is_empty() {
            gl.use_program(Some(self.dot_prog));
            if let Some(loc) = self.dot_half_loc {
                gl.uniform_2_f32(Some(&loc), half_w, half_h);
            }
            gl.bind_vertex_array(Some(self.dot_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.dot_vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                as_bytes(&self.dot_verts),
                glow::STREAM_DRAW,
            );
            let count = (self.dot_verts.len() / 8) as i32;
            gl.draw_arrays(glow::TRIANGLES, 0, count);
        }

        // Restore GL state cleanly for egui.
        gl.blend_func_separate(
            glow::SRC_ALPHA,
            glow::ONE_MINUS_SRC_ALPHA,
            glow::ONE,
            glow::ONE_MINUS_SRC_ALPHA,
        );
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        gl.bind_vertex_array(None);
        gl.use_program(None);
    }
}

fn as_bytes(slice: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 4) }
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let vs = gl.create_shader(glow::VERTEX_SHADER)?;
    gl.shader_source(vs, vert_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        let log = gl.get_shader_info_log(vs);
        gl.delete_shader(vs);
        return Err(format!("Vertex shader error: {log}"));
    }
    let fs = gl.create_shader(glow::FRAGMENT_SHADER)?;
    gl.shader_source(fs, frag_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        let log = gl.get_shader_info_log(fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        return Err(format!("Fragment shader error: {log}"));
    }
    let prog = gl.create_program()?;
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(prog) {
        let log = gl.get_program_info_log(prog);
        gl.delete_program(prog);
        return Err(format!("Shader link error: {log}"));
    }
    Ok(prog)
}

pub fn make_paint_callback(
    rect: eframe::egui::Rect,
    renderer: Arc<Mutex<Option<GlBrainRenderer>>>,
    threads: Arc<Vec<Thread>>,
    nodes: Arc<Vec<PlacedNode>>,
    state_snap: CortexStateSnapshot,
) -> eframe::egui::PaintCallback {
    let width = rect.width();
    let height = rect.height();
    let cb = egui_glow::CallbackFn::new(move |_info, painter| {
        let gl = painter.gl();
        let mut guard = renderer.lock().unwrap();
        if guard.is_none() {
            match unsafe { GlBrainRenderer::new(gl) } {
                Ok(r) => *guard = Some(r),
                Err(e) => {
                    eprintln!("Aion GL init error: {e}");
                    return;
                }
            }
        }
        if let Some(r) = guard.as_mut() {
            unsafe {
                r.paint(
                    gl,
                    width,
                    height,
                    &threads,
                    &nodes,
                    &state_snap.state,
                    &state_snap.active_threads,
                    &state_snap.active_neighbors,
                    state_snap.map_glow_rgb,
                );
            }
        }
    });
    eframe::egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    }
}

pub struct CortexStateSnapshot {
    pub state: CortexState,
    pub active_threads: BTreeSet<usize>,
    pub active_neighbors: BTreeSet<usize>,
    pub map_glow_rgb: [f32; 3],
}
