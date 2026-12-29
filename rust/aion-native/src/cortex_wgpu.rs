use crate::sculpture::{CortexState, PlacedNode, Region, Thread, Vec3};
use eframe::{
    egui::{self, Color32, Rect, Stroke},
    egui_wgpu::{self, CallbackResources, CallbackTrait},
    wgpu::{self as w, util::DeviceExt},
};
use std::collections::BTreeSet;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Camera {
    view: [f32; 4],
    rotation: [f32; 4],
    pan_time: [f32; 4],
    body_pull: [f32; 4],
    origin: [f32; 4],
    lag: [f32; 4],
    colors: [[f32; 4]; 8],
    lit: [u32; 64],
}

impl Camera {
    fn new(rect: Rect, s: &CortexState, active: &BTreeSet<usize>) -> Self {
        let p = s.projector(rect.width(), rect.height());
        let (yaw, pitch) = s.heading_pitch();
        let mut lit = [0; 64];
        for &i in active {
            lit[i / 32] |= 1 << (i % 32);
        }
        Self {
            view: [rect.width(), rect.height(), p.unit, s.zoom],
            rotation: [yaw.sin(), yaw.cos(), pitch.sin(), pitch.cos()],
            pan_time: [s.pan.x, s.pan.y, s.time, 7. * (1.1 * s.time).sin()],
            body_pull: [s.body.x, s.body.y, s.pull.x, s.pull.y],
            origin: [s.drag_origin.x, s.drag_origin.y, s.drag_origin.z, 0.],
            lag: [s.lag.x, s.lag.y, 0., 0.],
            colors: s.palette.colors().map(|[r, g, b]| [r, g, b, 1.]),
            lit,
        }
    }
}

// Core style.y is -1 at rest, or -2 minus path distance while conducting a pulse.
type Segment = [f32; 10];
fn geometry(threads: &[Thread]) -> (Vec<Segment>, u32) {
    assert!(threads.len() <= 2048);
    let mut cores = Vec::new();
    let mut fibers = Vec::new();
    for (i, t) in threads.iter().enumerate() {
        let segment = |a: Vec3, b: Vec3, width: f32, opacity: f32| {
            [
                a.x,
                a.y,
                a.z,
                b.x,
                b.y,
                b.z,
                width,
                opacity,
                t.color as f32,
                i as f32,
            ]
        };
        for pair in t.points.windows(2) {
            cores.push(segment(pair[0], pair[1], t.weight, -1.));
            fibers.push(segment(pair[0], pair[1], 3. * t.weight, 0.09));
        }
        for &p in t.points.iter().step_by(7) {
            fibers.push(segment(
                p,
                p,
                0.,
                if t.region == Region::Nerve { 1.9 } else { 1.25 },
            ));
        }
        let (width, alpha) = match t.region {
            Region::Nerve => (0.48, 0.61),
            Region::Spine => (0.56, 0.68),
            Region::Brain => (0.68, 0.79),
        };
        for path in &t.fibers {
            let mut start = path[0];
            for pair in path[1..].windows(2) {
                let [a, b] = [pair[0], pair[1]];
                let mid = |p: Vec3, q: Vec3| {
                    Vec3::new((p.x + q.x) * 0.5, (p.y + q.y) * 0.5, (p.z + q.z) * 0.5)
                };
                let end = mid(a, b);
                let ctrl = mid(mid(start, a), mid(a, end));
                fibers.push(segment(start, ctrl, width, alpha));
                fibers.push(segment(ctrl, end, width, alpha));
                start = end;
            }
            fibers.push(segment(start, *path.last().unwrap(), width, alpha));
        }
    }
    let split = cores.len() as u32;
    cores.extend(fibers);
    (cores, split)
}

struct Brain {
    network: crate::nerve_routes::Network,
    selection: Vec<(usize, Vec3)>,
    cores: Vec<Segment>,
    camera: w::Buffer,
    group: w::BindGroup,
    segments: w::Buffer,
    tubes: w::RenderPipeline,
    fibers: w::RenderPipeline,
    split: u32,
    count: u32,
}

pub fn install(cc: &eframe::CreationContext<'_>, threads: &[Thread]) -> crate::nerve_routes::Bundle {
    let rs = cc.wgpu_render_state.as_ref().expect("wgpu renderer");
    let device = &rs.device;
    let shader = device.create_shader_module(w::ShaderModuleDescriptor {
        label: Some("Aion cortex"),
        source: w::ShaderSource::Wgsl(include_str!("cortex.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: None,
        entries: &[w::BindGroupLayoutEntry {
            binding: 0,
            visibility: w::ShaderStages::VERTEX,
            ty: w::BindingType::Buffer {
                ty: w::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[&layout],
        push_constant_ranges: &[],
    });
    let pipeline = |solid: bool| {
        device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some(if solid {
                "Neural tubes"
            } else {
                "Woven filaments"
            }),
            layout: Some(&pipeline_layout),
            vertex: w::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[w::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Segment>() as u64,
                    step_mode: w::VertexStepMode::Instance,
                    attributes: &w::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4],
                }],
            },
            fragment: Some(w::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState {
                    format: rs.target_format,
                    blend: if solid {
                        None
                    } else {
                        Some(w::BlendState {
                            color: w::BlendComponent {
                                src_factor: w::BlendFactor::One,
                                dst_factor: w::BlendFactor::One,
                                operation: w::BlendOperation::Add,
                            },
                            alpha: w::BlendComponent::REPLACE,
                        })
                    },
                    write_mask: w::ColorWrites::ALL,
                })],
            }),
            primitive: w::PrimitiveState {
                topology: w::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(w::DepthStencilState {
                format: w::TextureFormat::Depth32Float,
                depth_write_enabled: solid,
                depth_compare: w::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: w::MultisampleState {
                count: 4,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        })
    };
    let camera = device.create_buffer(&w::BufferDescriptor {
        label: Some("Cortex camera"),
        size: std::mem::size_of::<Camera>() as u64,
        usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[w::BindGroupEntry {
            binding: 0,
            resource: camera.as_entire_binding(),
        }],
    });
    let (data, split) = geometry(threads);
    let segments = device.create_buffer_init(&w::util::BufferInitDescriptor {
        label: Some("Cortex paths"),
        contents: bytemuck::cast_slice(&data),
        usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
    });
    let network = crate::nerve_routes::Network::new(threads);
    let bundle = network.bundle();
    rs.renderer.write().callback_resources.insert(Brain {
        network,
        selection: vec![],
        cores: data[..split as usize].to_vec(),
        camera,
        group,
        segments,
        tubes: pipeline(true),
        fibers: pipeline(false),
        split,
        count: data.len() as u32,
    });
    bundle
}

struct Frame {
    camera: Camera,
    sites: Vec<(usize, Vec3)>,
}

impl CallbackTrait for Frame {
    fn prepare(
        &self,
        _: &w::Device,
        q: &w::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        res: &mut CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        let brain = res.get_mut::<Brain>().unwrap();
        if brain.selection != self.sites {
            brain.selection.clone_from(&self.sites);
            for core in &mut brain.cores {
                core[7] = -1.;
            }
            for (index, distance) in brain.network.trace(&self.sites) {
                brain.cores[index][7] = -2. - distance;
            }
            q.write_buffer(&brain.segments, 0, bytemuck::cast_slice(&brain.cores));
        }
        q.write_buffer(&brain.camera, 0, bytemuck::bytes_of(&self.camera));
        vec![]
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        res: &CallbackResources,
    ) {
        let b = res.get::<Brain>().unwrap();
        pass.set_bind_group(0, &b.group, &[]);
        pass.set_vertex_buffer(0, b.segments.slice(..));
        pass.set_pipeline(&b.tubes);
        pass.draw(0..14, 0..b.split);
        pass.set_pipeline(&b.fibers);
        pass.draw(0..4, b.split..b.count);
    }
}

pub fn draw(
    ui: &egui::Ui,
    rect: Rect,
    s: &CortexState,
    nodes: &[PlacedNode],
    active: &BTreeSet<usize>,
    neighbors: &BTreeSet<usize>,
) {
    let center = rect.center();
    let rgb = |[r, g, b]: [f32; 3], scale: f32| {
        Color32::from_rgb_additive((r * scale) as u8, (g * scale) as u8, (b * scale) as u8)
    };
    let painter = ui.painter().with_clip_rect(rect);
    let mut sites = Vec::new();
    if let Some(hi) = s.hovered_node {
        if let Some(src) = nodes.get(hi) {
            sites.push((src.thread_idx, src.tip));
            for &i in neighbors {
                let dst = &nodes[i];
                if i != hi && (src.links.contains(&dst.path) || dst.links.contains(&src.path)) {
                    sites.push((dst.thread_idx, dst.tip));
                }
            }
        }
    }
    let mut camera = Camera::new(rect, s, active);
    if sites.len() > 1 {
        camera.lag[2] = if s.paused {
            -1.
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(25));
            ui.input(|i| (i.time % 2.0) as f32)
        };
        camera.lag[3] = 1.;
    } else {
        sites.clear();
    }
    painter.add(egui_wgpu::Callback::new_paint_callback(
        rect,
        Frame { camera, sites },
    ));
    let proj = s.projector(rect.width(), rect.height());
    let xy = |p: Vec3| center + egui::vec2(p.x, p.y);
    let colors = s.palette.colors();
    for (i, node) in nodes.iter().enumerate() {
        let p = proj.project(node.tip);
        let pos = xy(p);
        let hot = neighbors.contains(&i);
        let dim = if !s.highlighted_paths.is_empty() && !hot {
            0.25
        } else if !hot && p.z < -20. {
            0.63
        } else {
            1.
        };
        let color = colors[node.color_idx % 8];
        let radius = if s.hovered_node == Some(i) {
            4.
        } else if hot {
            3.
        } else {
            1.85
        };
        let pulse = 1. + 0.1 * (s.time * 1.9 + node.pulse_phase).sin();
        for k in 1..=6 {
            painter.circle_filled(pos, radius * k as f32, rgb(color, dim * 85. / k as f32));
        }
        let white = rgb([1.; 3], 255. * dim);
        let stroke = Stroke::new(if hot { 1.3_f32 } else { 0.8 }, rgb(color, dim * 180.));
        if node.is_source {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos - egui::vec2(0., radius * 2.),
                    pos + egui::vec2(radius * 2., 0.),
                    pos + egui::vec2(0., radius * 2.),
                    pos - egui::vec2(radius * 2., 0.),
                ],
                white,
                stroke,
            ));
        } else {
            painter.circle_stroke(pos, radius * 2.45 * pulse, stroke);
            painter.circle_filled(pos, radius, white);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_preserves_paths_and_depth() {
        let threads = crate::sculpture::make_sculpture();
        let (data, split) = geometry(&threads);
        assert_eq!(
            split as usize,
            threads.iter().map(|t| t.points.len() - 1).sum::<usize>()
        );
        assert!(data.len() > split as usize * 2);
        assert!(data.iter().flatten().all(|x| x.is_finite()));
        assert!(data.iter().any(|v| v[2] > 100.));
        assert!(data.iter().any(|v| v[2] < -100.));
        assert_eq!(std::mem::size_of::<Camera>(), 480);
    }
}
