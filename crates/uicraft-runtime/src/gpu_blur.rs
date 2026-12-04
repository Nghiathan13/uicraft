//! GPU BackdropBlur (Glassmorphism) — Khởi tạo lười (0 MB VRAM nếu scene không dùng blur).
//!
//! Chạy Separable 9-tap Gaussian Blur hai chiều (`ping-pong` texture) ngay trên vùng nền
//! `backing_tex` đã vẽ trước đó, sau đó ghép lại với bo góc SDF + phủ màu `tint` + tôn trọng
//! `clip_rect`, `clip_radius` và `scissor_rect(region)` (khớp 100% Partial Damage!).

use bytemuck::{Pod, Zeroable};

use crate::damage::DamageRect;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurUniforms {
    viewport: [f32; 2],
    direction: [f32; 2],
    rect_px: [f32; 4],
    clip_rect: [f32; 4],
    rounded_clip: [f32; 4],
    tint: [f32; 4],
    params: [f32; 4], // radius_px, blur_step_px, clip_radius_px, _pad
}

#[derive(Clone, Copy)]
pub(crate) struct BlurOp {
    pub(crate) region: DamageRect,
    pub(crate) rect_px: [f32; 4],
    pub(crate) radius_px: f32,
    pub(crate) blur_radius_px: f32,
    pub(crate) tint: [f32; 4],
    pub(crate) clip_rect: [f32; 4],
    pub(crate) rounded_clip: [f32; 4],
    pub(crate) clip_radius: f32,
}

pub(crate) struct GpuBlurState {
    format: wgpu::TextureFormat,
    bind_group_layout: wgpu::BindGroupLayout,
    blur_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    uniform_h: wgpu::Buffer,
    uniform_v: wgpu::Buffer,
    uniform_comp: wgpu::Buffer,
    tex_size: (u32, u32),
    tex_a: Option<wgpu::Texture>,
    view_a: Option<wgpu::TextureView>,
    tex_b: Option<wgpu::Texture>,
    view_b: Option<wgpu::TextureView>,
    bg_a_h: Option<wgpu::BindGroup>,
    bg_b_v: Option<wgpu::BindGroup>,
    bg_a_comp: Option<wgpu::BindGroup>,
}

impl GpuBlurState {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("uicraft-runtime-blur-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()),
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("uicraft-runtime-blur-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uicraft-runtime-blur-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("uicraft-runtime-blur-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("uicraft-runtime-blur-pass-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_blur"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("uicraft-runtime-blur-composite-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_rect"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_composite"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let mk_ubuf = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<BlurUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };

        Self {
            format,
            bind_group_layout,
            blur_pipeline,
            composite_pipeline,
            sampler,
            uniform_h: mk_ubuf("uicraft-blur-u-h"),
            uniform_v: mk_ubuf("uicraft-blur-u-v"),
            uniform_comp: mk_ubuf("uicraft-blur-u-comp"),
            tex_size: (0, 0),
            tex_a: None,
            view_a: None,
            tex_b: None,
            view_b: None,
            bg_a_h: None,
            bg_b_v: None,
            bg_a_comp: None,
        }
    }

    fn ensure_textures(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.tex_size == (w, h) && self.tex_a.is_some() {
            return;
        }
        let mk_tex = |label: &str| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };
        let (tex_a, view_a) = mk_tex("uicraft-blur-ping");
        let (tex_b, view_b) = mk_tex("uicraft-blur-pong");

        let mk_bg = |label: &str, ubuf: &wgpu::Buffer, view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };

        self.bg_a_h = Some(mk_bg("uicraft-blur-bg-a-h", &self.uniform_h, &view_a));
        self.bg_b_v = Some(mk_bg("uicraft-blur-bg-b-v", &self.uniform_v, &view_b));
        self.bg_a_comp = Some(mk_bg("uicraft-blur-bg-a-comp", &self.uniform_comp, &view_a));
        self.tex_a = Some(tex_a);
        self.view_a = Some(view_a);
        self.tex_b = Some(tex_b);
        self.view_b = Some(view_b);
        self.tex_size = (w, h);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_tex: &wgpu::Texture,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        op: BlurOp,
    ) {
        let w = width.max(1);
        let h = height.max(1);
        self.ensure_textures(device, w, h);

        let Some(ref tex_a) = self.tex_a else { return };
        let Some(ref view_a) = self.view_a else {
            return;
        };
        let Some(ref view_b) = self.view_b else {
            return;
        };
        let Some(ref bg_a_h) = self.bg_a_h else {
            return;
        };
        let Some(ref bg_b_v) = self.bg_b_v else {
            return;
        };
        let Some(ref bg_a_comp) = self.bg_a_comp else {
            return;
        };

        // 1. Copy current backing framebuffer into ping texture `tex_a`.
        encoder.copy_texture_to_texture(
            target_tex.as_image_copy(),
            tex_a.as_image_copy(),
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        let wf = w as f32;
        let hf = h as f32;
        let step = (op.blur_radius_px / 4.0).clamp(0.5, 16.0);

        let u_h = BlurUniforms {
            viewport: [wf, hf],
            direction: [1.0 / wf, 0.0],
            rect_px: op.rect_px,
            clip_rect: op.clip_rect,
            rounded_clip: op.rounded_clip,
            tint: op.tint,
            params: [op.radius_px, step, op.clip_radius, 0.0],
        };
        let u_v = BlurUniforms {
            direction: [0.0, 1.0 / hf],
            ..u_h
        };
        let u_comp = BlurUniforms {
            direction: [0.0, 0.0],
            ..u_h
        };
        queue.write_buffer(&self.uniform_h, 0, bytemuck::bytes_of(&u_h));
        queue.write_buffer(&self.uniform_v, 0, bytemuck::bytes_of(&u_v));
        queue.write_buffer(&self.uniform_comp, 0, bytemuck::bytes_of(&u_comp));

        // Tính scissor mở rộng quanh rect để chỉ blur đúng vùng cần thiết (nhanh hơn nhiều trên màn hình lớn!).
        let pad = (op.blur_radius_px.ceil() as u32).saturating_add(4);
        let rx0 = (op.rect_px[0].floor().max(0.0) as u32).saturating_sub(pad);
        let ry0 = (op.rect_px[1].floor().max(0.0) as u32).saturating_sub(pad);
        let rx1 = ((op.rect_px[0] + op.rect_px[2]).ceil().max(0.0) as u32)
            .saturating_add(pad)
            .min(w);
        let ry1 = ((op.rect_px[1] + op.rect_px[3]).ceil().max(0.0) as u32)
            .saturating_add(pad)
            .min(h);
        if rx1 <= rx0 || ry1 <= ry0 {
            return;
        }

        // 2. Separable Blur: Horizontal (tex_a -> tex_b), Vertical (tex_b -> tex_a) x 2 passes cho mịn Gaussian!
        for _ in 0..2 {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("uicraft-blur-h"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: view_b,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_scissor_rect(rx0, ry0, rx1 - rx0, ry1 - ry0);
                pass.set_pipeline(&self.blur_pipeline);
                pass.set_bind_group(0, bg_a_h, &[]);
                pass.draw(0..6, 0..1);
            }
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("uicraft-blur-v"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: view_a,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_scissor_rect(rx0, ry0, rx1 - rx0, ry1 - ry0);
                pass.set_pipeline(&self.blur_pipeline);
                pass.set_bind_group(0, bg_b_v, &[]);
                pass.draw(0..6, 0..1);
            }
        }

        // 3. Composite blurred texture onto target framebuffer with rounded SDF + tint + exact damage scissor!
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("uicraft-blur-composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, wf, hf, 0.0, 1.0);
            pass.set_scissor_rect(op.region.x, op.region.y, op.region.width, op.region.height);
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, bg_a_comp, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}
