//! Custom GPU WGSL Fragment Shader Escape Hatch (`gpu_shader.rs`) — Khởi tạo lười, 0 dep mới.
//!
//! Ứng dụng chỉ cần viết hàm WGSL:
//! ```wgsl
//! fn fs_custom(in: CustomIn) -> vec4<f32> {
//!     return vec4<f32>(in.uv.x, in.uv.y, user_data[0].x, 1.0);
//! }
//! ```
//! Engine tự động bọc vertex shader, chuẩn hóa `in.uv`/`in.local_px`/`in.quad_size`/`in.frag_px`,
//! nạp tối đa 16 `vec4<f32>` uniform tùy biến (`user_data[0..16]`), cắt bo góc SDF `radius`,
//! tôn trọng `PushClip`/`PushRoundedClip` và `set_scissor_rect` (Exact Partial Damage!).

use std::borrow::Cow;
use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use crate::damage::DamageRect;

const MAX_USER_VEC4S: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CustomShaderUniforms {
    viewport: [f32; 2],
    _pad0: [f32; 2],
    rect_px: [f32; 4],
    clip_rect: [f32; 4],
    rounded_clip: [f32; 4],
    params: [f32; 4], // radius_px, clip_radius_px, scale, _pad
    user_data: [[f32; 4]; MAX_USER_VEC4S],
}

#[derive(Clone)]
pub(crate) struct CustomShaderOp {
    pub(crate) region: DamageRect,
    pub(crate) shader_id: u64,
    pub(crate) wgsl_body: Cow<'static, str>,
    pub(crate) rect_px: [f32; 4],
    pub(crate) radius_px: f32,
    pub(crate) scale: f32,
    pub(crate) clip_rect: [f32; 4],
    pub(crate) rounded_clip: [f32; 4],
    pub(crate) clip_radius: f32,
    pub(crate) uniforms: [[f32; 4]; MAX_USER_VEC4S],
}

const WGSL_PRELUDE: &str = r#"
struct CustomSysUniforms {
    viewport: vec2<f32>,
    _pad0: vec2<f32>,
    rect_px: vec4<f32>,
    clip_rect: vec4<f32>,
    rounded_clip: vec4<f32>,
    params: vec4<f32>,
    user_data: array<vec4<f32>, 16>,
};

@group(0) @binding(0)
var<uniform> sys: CustomSysUniforms;

struct CustomIn {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local_px: vec2<f32>,
    @location(2) quad_size: vec2<f32>,
    @location(3) frag_px: vec2<f32>,
};

@vertex
fn vs_custom(@builtin(vertex_index) vid: u32) -> CustomIn {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let unit = corners[vid];
    let px = sys.rect_px.xy + unit * sys.rect_px.zw;
    let vp = max(sys.viewport, vec2<f32>(1.0));
    let ndc = vec2<f32>(
        (px.x / vp.x) * 2.0 - 1.0,
        1.0 - (px.y / vp.y) * 2.0,
    );
    var out: CustomIn;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = unit;
    out.local_px = unit * sys.rect_px.zw;
    out.quad_size = sys.rect_px.zw;
    out.frag_px = px;
    return out;
}

fn custom_rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - vec2<f32>(r));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_custom_entry(in: CustomIn) -> @location(0) vec4<f32> {
    if (in.frag_px.x < sys.clip_rect.x || in.frag_px.x > sys.clip_rect.z ||
        in.frag_px.y < sys.clip_rect.y || in.frag_px.y > sys.clip_rect.w) {
        discard;
    }
    var clip_cov = 1.0;
    let clip_radius = sys.params.y;
    if (clip_radius > 0.0) {
        let clip_half = (sys.rounded_clip.zw - sys.rounded_clip.xy) * 0.5;
        let clip_center = (sys.rounded_clip.xy + sys.rounded_clip.zw) * 0.5;
        let clip_dist = custom_rounded_box_sdf(in.frag_px - clip_center, clip_half, clip_radius);
        clip_cov = 1.0 - smoothstep(-0.5, 0.5, clip_dist);
        if (clip_cov <= 0.001) {
            discard;
        }
    }
    let half_size = in.quad_size * 0.5;
    let dist = custom_rounded_box_sdf(in.local_px - half_size, half_size, sys.params.x);
    let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
    let mask = cov * clip_cov;
    if (mask <= 0.001) {
        discard;
    }
    let col = fs_custom(in);
    return vec4<f32>(col.rgb, col.a * mask);
}
"#;

pub(crate) struct GpuCustomShaderState {
    format: wgpu::TextureFormat,
    pipeline_layout: wgpu::PipelineLayout,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipelines: HashMap<u64, wgpu::RenderPipeline>,
}

impl GpuCustomShaderState {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uicraft-custom-shader-bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("uicraft-custom-shader-pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uicraft-custom-shader-uniforms"),
            size: std::mem::size_of::<CustomShaderUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("uicraft-custom-shader-bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        Self {
            format,
            pipeline_layout,
            uniform_buf,
            bind_group,
            pipelines: HashMap::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn execute(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        op: &CustomShaderOp,
    ) {
        let pipeline = self.pipelines.entry(op.shader_id).or_insert_with(|| {
            let full_wgsl = format!("{WGSL_PRELUDE}\n{}", op.wgsl_body);
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("uicraft-user-custom-wgsl"),
                source: wgpu::ShaderSource::Wgsl(full_wgsl.into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("uicraft-user-custom-pipeline"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_custom"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_custom_entry"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.format,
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
            })
        });

        let uniforms = CustomShaderUniforms {
            viewport: [width.max(1) as f32, height.max(1) as f32],
            _pad0: [0.0; 2],
            rect_px: op.rect_px,
            clip_rect: op.clip_rect,
            rounded_clip: op.rounded_clip,
            params: [op.radius_px, op.clip_radius, op.scale, 0.0],
            user_data: op.uniforms,
        };
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("uicraft-custom-shader-pass"),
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
        pass.set_viewport(
            0.0,
            0.0,
            width.max(1) as f32,
            height.max(1) as f32,
            0.0,
            1.0,
        );
        pass.set_scissor_rect(op.region.x, op.region.y, op.region.width, op.region.height);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..6, 0..1);
    }
}
