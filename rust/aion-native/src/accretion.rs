//! A ray through the volume and a projected memory use the same camera basis.
//! The dust instances are rendering primitives only. No note data enters this pass.
use eframe::{
    egui::{Painter, Rect},
    egui_wgpu::{self, CallbackResources, CallbackTrait},
    wgpu::{self as w, util::DeviceExt},
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct View {
    pub frame: [f32; 4],
    pub center: [f32; 4],
    pub right: [f32; 4],
    pub down: [f32; 4],
    pub towards: [f32; 4],
}

const COUNT: u32 = 59000;

struct Disk {
    uniform: w::Buffer,
    grains: w::Buffer,
    group: w::BindGroup,
    volume: w::RenderPipeline,
    dust: w::RenderPipeline,
}

pub fn install(cc: &eframe::CreationContext<'_>) {
    let rs = cc.wgpu_render_state.as_ref().unwrap();
    let d = &rs.device;
    let shader = d.create_shader_module(w::ShaderModuleDescriptor {
        label: Some("Accretion volume"),
        source: w::ShaderSource::Wgsl(include_str!("accretion.wgsl").into()),
    });
    let uniform = d.create_buffer(&w::BufferDescriptor {
        label: None,
        size: std::mem::size_of::<View>() as u64,
        usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    // Periodic trilinear value noise, sampled in world space.
    let mut seed = 79231u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / 16777216.
    };
    let noise: Vec<u8> = (0..64 * 64 * 64).map(|_| (random() * 256.) as u8).collect();
    let volume = d.create_texture_with_data(
        &rs.queue,
        &w::TextureDescriptor {
            label: Some("Gas density"),
            size: w::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 64,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D3,
            format: w::TextureFormat::R8Unorm,
            usage: w::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        w::util::TextureDataOrder::LayerMajor,
        &noise,
    );
    let sampler = d.create_sampler(&w::SamplerDescriptor {
        address_mode_u: w::AddressMode::Repeat,
        address_mode_v: w::AddressMode::Repeat,
        address_mode_w: w::AddressMode::Repeat,
        mag_filter: w::FilterMode::Linear,
        min_filter: w::FilterMode::Linear,
        ..Default::default()
    });
    let bindings = d.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            w::BindingType::Buffer {
                ty: w::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            w::BindingType::Texture {
                sample_type: w::TextureSampleType::Float { filterable: true },
                view_dimension: w::TextureViewDimension::D3,
                multisampled: false,
            },
            w::BindingType::Sampler(w::SamplerBindingType::Filtering),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, ty)| w::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: w::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect::<Vec<_>>(),
    });
    let group = d.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout: &bindings,
        entries: &[
            w::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            w::BindGroupEntry {
                binding: 1,
                resource: w::BindingResource::TextureView(&volume.create_view(&Default::default())),
            },
            w::BindGroupEntry {
                binding: 2,
                resource: w::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let layout = d.create_pipeline_layout(&w::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[&bindings],
        push_constant_ranges: &[],
    });
    let pipeline = |dust: bool| {
        let buffer = [w::VertexBufferLayout {
            array_stride: 16,
            step_mode: w::VertexStepMode::Instance,
            attributes: &w::vertex_attr_array![0=>Float32x4],
        }];
        d.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: w::VertexState {
                module: &shader,
                entry_point: Some(if dust { "grain" } else { "rays" }),
                compilation_options: Default::default(),
                buffers: if dust { &buffer } else { &[] },
            },
            fragment: Some(w::FragmentState {
                module: &shader,
                entry_point: Some(if dust { "spark" } else { "gas" }),
                compilation_options: Default::default(),
                targets: &[Some(w::ColorTargetState {
                    format: rs.target_format,
                    blend: Some(if dust {
                        w::BlendState {
                            color: w::BlendComponent {
                                src_factor: w::BlendFactor::One,
                                dst_factor: w::BlendFactor::One,
                                operation: w::BlendOperation::Add,
                            },
                            alpha: w::BlendComponent::OVER,
                        }
                    } else {
                        w::BlendState::PREMULTIPLIED_ALPHA_BLENDING
                    }),
                    write_mask: w::ColorWrites::ALL,
                })],
            }),
            primitive: w::PrimitiveState {
                topology: w::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(w::DepthStencilState {
                format: w::TextureFormat::Depth32Float,
                depth_write_enabled: !dust,
                depth_compare: if dust {
                    w::CompareFunction::LessEqual
                } else {
                    w::CompareFunction::Always
                },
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
    let mut grains = Vec::with_capacity(COUNT as usize);
    for i in 0..COUNT {
        let r = 0.29 + 1.96 * random().powf(1.65);
        let a = if i % 3 == 0 {
            random() * std::f32::consts::TAU
        } else {
            (i % 13) as f32 * (std::f32::consts::TAU / 13.)
                + 5.2 * r.ln()
                + (random() + random() - 1.) * 0.22
        };
        let h = (random() + random() + random() - 1.5) * r * if i % 7 == 0 { 0.24 } else { 0.049 };
        grains.push([r, a, h, random()]);
    }
    let grains = d.create_buffer_init(&w::util::BufferInitDescriptor {
        label: Some("Incandescent dust"),
        contents: bytemuck::cast_slice(&grains),
        usage: w::BufferUsages::VERTEX,
    });
    rs.renderer.write().callback_resources.insert(Disk {
        uniform,
        grains,
        group,
        volume: pipeline(false),
        dust: pipeline(true),
    });
}

impl View {
    pub fn paint(self, painter: &Painter, rect: Rect) {
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, self));
    }
}
impl CallbackTrait for View {
    fn prepare(
        &self,
        _: &w::Device,
        q: &w::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        _: &mut w::CommandEncoder,
        res: &mut CallbackResources,
    ) -> Vec<w::CommandBuffer> {
        let disk = res.get::<Disk>().unwrap();
        q.write_buffer(&disk.uniform, 0, bytemuck::bytes_of(self));
        vec![]
    }
    fn paint(
        &self,
        _: eframe::egui::PaintCallbackInfo,
        pass: &mut w::RenderPass<'static>,
        res: &CallbackResources,
    ) {
        let disk = res.get::<Disk>().unwrap();
        pass.set_bind_group(0, &disk.group, &[]);
        pass.set_pipeline(&disk.volume);
        pass.draw(0..4, 0..1);
        pass.set_pipeline(&disk.dust);
        pass.set_vertex_buffer(0, disk.grains.slice(..));
        pass.draw(0..4, 0..COUNT);
    }
}
