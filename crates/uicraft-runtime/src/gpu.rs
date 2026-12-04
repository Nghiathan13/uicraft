//! GPU Backend (`wgpu 30`): Instanced SDF Quad + Dynamic `R8Unorm` Glyph Atlas
//! kèm **Exact Pixel Damage Partial Rendering (`LoadOp::Load` + `set_scissor_rect`)** trên
//! **Persistent Backing Texture** (tránh hoàn toàn lỗi double/triple buffering của swapchain!).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use cosmic_text::{CacheKey, SubpixelBin};
use winit::window::Window;

use crate::damage::{DamageRect, DamageReport, cmd_visual_bounds, text_visual_bounds};
use crate::gpu_blur::{BlurOp, GpuBlurState};
use crate::gpu_path::GpuVectorCache;
use crate::gpu_shader::{CustomShaderOp, GpuCustomShaderState};
use crate::image::{ImageData, ImageId};
use crate::raster::{RasterClip, RasterRoundedRect, snap_text_clip};
use crate::scene::{Color, DrawCmd, Scene, intersect_clip};
use crate::text::{
    DecorationRect, GlyphBitmap, GlyphContent, PositionedGlyph, SubpixelMode, TextEngine,
    grayscale_glyph_params, text_origin_px,
};

const ATLAS_SIZE: u32 = 1024;
const ATLAS_PAD: u32 = 1;
const IMAGE_ATLAS_INIT_SIZE: u32 = 64;
const IMAGE_ATLAS_MAX_SIZE: u32 = 2048;
const IMAGE_ATLAS_PAD: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    viewport: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuQuad {
    pos_size: [f32; 4],
    clip_rect: [f32; 4],
    color: [f32; 4],
    uv_rect: [f32; 4],
    params: [f32; 4],
    color2: [f32; 4],
    clip_extra: [f32; 4],
    rounded_clip: [f32; 4],
}

#[derive(Clone, Copy)]
struct AtlasEntry {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    width: f32,
    height: f32,
    left: f32,
    top: f32,
}

#[derive(Clone, Copy)]
struct AtlasRecord {
    entry: Option<AtlasEntry>,
    last_used: u64,
}

/// Bộ đóng gói shelf cho `1024x1024` `R8Unorm` GPU Glyph Atlas có **Bounded LRU tracking**
/// để kiểm soát Peak RAM & VRAM ổn định khi chạy dài hạn.
struct GlyphAtlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    entries: HashMap<CacheKey, AtlasRecord>,
    max_entries: usize,
    tick: u64,
    evictions: u64,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
}

impl GlyphAtlas {
    fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("uicraft-runtime-glyph-atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            entries: HashMap::with_capacity(512),
            max_entries: 4096,
            tick: 0,
            evictions: 0,
            cursor_x: ATLAS_PAD,
            cursor_y: ATLAS_PAD,
            row_height: 0,
        }
    }

    fn reset(&mut self) {
        self.evictions += self.entries.len() as u64;
        self.entries.clear();
        self.cursor_x = ATLAS_PAD;
        self.cursor_y = ATLAS_PAD;
        self.row_height = 0;
    }

    fn get_or_upload_alpha(
        &mut self,
        queue: &wgpu::Queue,
        key: CacheKey,
        bmp: &GlyphBitmap,
    ) -> Option<AtlasEntry> {
        let (width, height, left, top, alpha) =
            (bmp.width, bmp.height, bmp.left, bmp.top, &bmp.data);
        self.tick = self.tick.wrapping_add(1);
        let now_tick = self.tick;
        if let Some(rec) = self.entries.get_mut(&key) {
            rec.last_used = now_tick;
            return rec.entry;
        }
        if width == 0
            || height == 0
            || width + ATLAS_PAD * 2 > ATLAS_SIZE
            || height + ATLAS_PAD * 2 > ATLAS_SIZE
        {
            self.entries.insert(
                key,
                AtlasRecord {
                    entry: None,
                    last_used: now_tick,
                },
            );
            return None;
        }

        if self.entries.len() >= self.max_entries {
            self.reset();
        }
        if self.cursor_x + width + ATLAS_PAD > ATLAS_SIZE {
            self.cursor_x = ATLAS_PAD;
            self.cursor_y += self.row_height + ATLAS_PAD;
            self.row_height = 0;
        }
        if self.cursor_y + height + ATLAS_PAD > ATLAS_SIZE {
            self.reset();
        }

        let x = self.cursor_x;
        let y = self.cursor_y;
        self.cursor_x += width + ATLAS_PAD;
        self.row_height = self.row_height.max(height);

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            alpha,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let inv = 1.0 / ATLAS_SIZE as f32;
        let entry = AtlasEntry {
            u0: x as f32 * inv,
            v0: y as f32 * inv,
            u1: (x + width) as f32 * inv,
            v1: (y + height) as f32 * inv,
            width: width as f32,
            height: height as f32,
            left: left as f32,
            top: top as f32,
        };
        self.entries.insert(
            key,
            AtlasRecord {
                entry: Some(entry),
                last_used: now_tick,
            },
        );
        Some(entry)
    }

    fn get_cached(&mut self, key: CacheKey) -> Option<Option<AtlasEntry>> {
        self.tick = self.tick.wrapping_add(1);
        let now_tick = self.tick;
        if let Some(rec) = self.entries.get_mut(&key) {
            rec.last_used = now_tick;
            Some(rec.entry)
        } else {
            None
        }
    }

    fn insert_empty(&mut self, key: CacheKey) {
        self.tick = self.tick.wrapping_add(1);
        self.entries.insert(
            key,
            AtlasRecord {
                entry: None,
                last_used: self.tick,
            },
        );
    }
}

#[derive(Clone, Copy)]
struct ImageAtlasEntry {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
}

#[derive(Clone, Copy)]
struct ImageAtlasRecord {
    entry: ImageAtlasEntry,
    last_used: u64,
}

/// Bộ đóng gói shelf cho GPU Image / Icon Texture Atlas (`64×64` khởi đầu → tự nâng cấp lên `2048×2048`
/// ngay khi có ảnh/emoji đầu tiên, tiết kiệm ~16 MB VRAM/RAM cho app thuần vector & chữ!).
/// Tự động cache theo [`ImageId`] (băm nội dung 64-bit) — không upload lại giữa các frame!
struct ImageAtlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: u32,
    entries: HashMap<ImageId, ImageAtlasRecord>,
    max_entries: usize,
    tick: u64,
    generation: u64,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
}

impl ImageAtlas {
    fn create_tex(device: &wgpu::Device, size: u32) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("uicraft-runtime-image-atlas"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    fn new(device: &wgpu::Device) -> Self {
        let (texture, view) = Self::create_tex(device, IMAGE_ATLAS_INIT_SIZE);
        Self {
            texture,
            view,
            size: IMAGE_ATLAS_INIT_SIZE,
            entries: HashMap::new(),
            max_entries: 2048,
            tick: 0,
            generation: 0,
            cursor_x: IMAGE_ATLAS_PAD,
            cursor_y: IMAGE_ATLAS_PAD,
            row_height: 0,
        }
    }

    /// Nâng cấp lười lên `IMAGE_ATLAS_MAX_SIZE` trước khi cấp phát ô ảnh/emoji đầu tiên.
    /// Trả về `true` nếu texture đã được tạo lại (cần làm mới bind group).
    fn ensure_active(&mut self, device: &wgpu::Device) -> bool {
        if self.size >= IMAGE_ATLAS_MAX_SIZE {
            return false;
        }
        let (texture, view) = Self::create_tex(device, IMAGE_ATLAS_MAX_SIZE);
        self.texture = texture;
        self.view = view;
        self.size = IMAGE_ATLAS_MAX_SIZE;
        self.reset();
        true
    }

    fn reset(&mut self) {
        self.entries.clear();
        self.generation = self.generation.wrapping_add(1);
        self.cursor_x = IMAGE_ATLAS_PAD;
        self.cursor_y = IMAGE_ATLAS_PAD;
        self.row_height = 0;
    }

    /// Tải trực tiếp bitmap RGBA8 tỷ lệ 1:1 (dùng cho Color Emoji & Subpixel LCD mask) với UV chính xác từng texel.
    /// Trả về `(Option<ImageAtlasEntry>, resized)` với `resized == true` nếu cần tạo lại bind group.
    fn upload_rgba_exact(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        w: u32,
        h: u32,
        rgba: &[u8],
    ) -> (Option<ImageAtlasEntry>, bool) {
        if w == 0
            || h == 0
            || w + IMAGE_ATLAS_PAD * 2 > IMAGE_ATLAS_MAX_SIZE
            || h + IMAGE_ATLAS_PAD * 2 > IMAGE_ATLAS_MAX_SIZE
            || rgba.len() != (w as usize) * (h as usize) * 4
        {
            return (None, false);
        }
        let resized = self.ensure_active(device);
        let atlas_sz = self.size;
        if self.cursor_x + w + IMAGE_ATLAS_PAD > atlas_sz {
            self.cursor_x = IMAGE_ATLAS_PAD;
            self.cursor_y += self.row_height + IMAGE_ATLAS_PAD;
            self.row_height = 0;
        }
        if self.cursor_y + h + IMAGE_ATLAS_PAD > atlas_sz {
            self.reset();
        }

        let x = self.cursor_x;
        let y = self.cursor_y;
        self.cursor_x += w + IMAGE_ATLAS_PAD;
        self.row_height = self.row_height.max(h);

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        let inv = 1.0 / atlas_sz as f32;
        (
            Some(ImageAtlasEntry {
                u0: x as f32 * inv,
                v0: y as f32 * inv,
                u1: (x + w) as f32 * inv,
                v1: (y + h) as f32 * inv,
            }),
            resized,
        )
    }

    fn get_or_upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageData,
    ) -> (Option<ImageAtlasEntry>, bool) {
        self.tick = self.tick.wrapping_add(1);
        let now_tick = self.tick;
        let id = image.id();
        if let Some(rec) = self.entries.get_mut(&id) {
            rec.last_used = now_tick;
            return (Some(rec.entry), false);
        }

        let w = image.width();
        let h = image.height();
        if w == 0
            || h == 0
            || w + IMAGE_ATLAS_PAD * 2 > IMAGE_ATLAS_MAX_SIZE
            || h + IMAGE_ATLAS_PAD * 2 > IMAGE_ATLAS_MAX_SIZE
        {
            return (None, false);
        }

        let resized = self.ensure_active(device);
        let atlas_sz = self.size;
        if self.entries.len() >= self.max_entries {
            self.reset();
        }
        if self.cursor_x + w + IMAGE_ATLAS_PAD > atlas_sz {
            self.cursor_x = IMAGE_ATLAS_PAD;
            self.cursor_y += self.row_height + IMAGE_ATLAS_PAD;
            self.row_height = 0;
        }
        if self.cursor_y + h + IMAGE_ATLAS_PAD > atlas_sz {
            self.reset();
        }

        let x = self.cursor_x;
        let y = self.cursor_y;
        self.cursor_x += w + IMAGE_ATLAS_PAD;
        self.row_height = self.row_height.max(h);

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            image.rgba(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        let inv = 1.0 / atlas_sz as f32;
        let entry = ImageAtlasEntry {
            u0: (x as f32 + 0.5) * inv,
            v0: (y as f32 + 0.5) * inv,
            u1: ((x + w) as f32 - 0.5) * inv,
            v1: ((y + h) as f32 - 0.5) * inv,
        };
        self.entries.insert(
            id,
            ImageAtlasRecord {
                entry,
                last_used: now_tick,
            },
        );
        (Some(entry), resized)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BatchPipeline {
    Main,
    Subpixel,
}

#[derive(Clone, Copy)]
struct RgbaGlyphEntry {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    width: f32,
    height: f32,
    left: f32,
    top: f32,
    content: GlyphContent,
}

enum RenderOp {
    Draw {
        region: DamageRect,
        pipe: BatchPipeline,
        range: Range<u32>,
    },
    BackdropBlur(BlurOp),
    CustomShader(Box<CustomShaderOp>),
}

/// Lõi GPU pipeline dùng chung cho cả cửa sổ thật và offscreen headless.
struct GpuCore {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target_format: wgpu::TextureFormat,
    shader: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    bind_group_layout: wgpu::BindGroupLayout,
    atlas_sampler: wgpu::Sampler,
    image_sampler: wgpu::Sampler,
    pipeline: wgpu::RenderPipeline,
    /// Biên dịch lười 2 pipeline Subpixel LCD chỉ khi lần đầu gặp `SubpixelMode::Rgb | Bgr`.
    subpixel_pipelines: Option<(wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    /// Khởi tạo lười GPU BackdropBlur (0 MB VRAM nếu scene không dùng kính mờ).
    blur_state: Option<GpuBlurState>,
    /// Khởi tạo lười Custom WGSL Fragment Shader escape hatch.
    custom_shader_state: Option<GpuCustomShaderState>,
    /// Bounded LRU cache cho 2D Vector `Path` & `SvgIcon` (upload 1 lần vào `ImageAtlas`).
    vector_cache: GpuVectorCache,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    atlas: GlyphAtlas,
    font_generation: u64,
    image_atlas: ImageAtlas,
    rgba_glyph_cache: HashMap<(CacheKey, SubpixelMode), Option<RgbaGlyphEntry>>,
    rgba_glyph_gen: u64,
    instance_buf: wgpu::Buffer,
    instance_capacity: usize,
    quads: Vec<GpuQuad>,
    ops: Vec<RenderOp>,
    /// Bộ đệm tái sử dụng — tránh cấp phát `Vec` cho từng `DrawText` / `DrawRichText` & `clip_stack`!
    scratch_glyphs: Vec<PositionedGlyph>,
    scratch_bgs: Vec<DecorationRect>,
    scratch_decs: Vec<DecorationRect>,
    clip_stack: Vec<RasterClip>,
}

const INSTANCE_ATTRS: [wgpu::VertexAttribute; 8] = [
    wgpu::VertexAttribute {
        offset: 0,
        shader_location: 0,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 16,
        shader_location: 1,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 32,
        shader_location: 2,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 48,
        shader_location: 3,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 64,
        shader_location: 4,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 80,
        shader_location: 5,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 96,
        shader_location: 6,
        format: wgpu::VertexFormat::Float32x4,
    },
    wgpu::VertexAttribute {
        offset: 112,
        shader_location: 7,
        format: wgpu::VertexFormat::Float32x4,
    },
];

fn quad_instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuQuad>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &INSTANCE_ATTRS,
    }
}

fn create_core_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    atlas_view: &wgpu::TextureView,
    atlas_sampler: &wgpu::Sampler,
    image_view: &wgpu::TextureView,
    image_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("uicraft-runtime-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(atlas_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(atlas_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(image_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(image_sampler),
            },
        ],
    })
}

impl GpuCore {
    fn new(device: wgpu::Device, queue: wgpu::Queue, target_format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("uicraft-runtime-sdf-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uicraft-runtime-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let atlas = GlyphAtlas::new(&device);
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("uicraft-runtime-atlas-sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let image_atlas = ImageAtlas::new(&device);
        let image_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("uicraft-runtime-image-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uicraft-runtime-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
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
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = create_core_bind_group(
            &device,
            &bind_group_layout,
            &uniform_buf,
            &atlas.view,
            &atlas_sampler,
            &image_atlas.view,
            &image_sampler,
        );

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("uicraft-runtime-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let instance_layout = quad_instance_layout();

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("uicraft-runtime-sdf-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(instance_layout)],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let initial_cap = 1024usize;
        let instance_buf = create_instance_buffer(&device, initial_cap);

        Self {
            device,
            queue,
            target_format,
            shader,
            pipeline_layout,
            bind_group_layout,
            atlas_sampler,
            image_sampler,
            pipeline,
            subpixel_pipelines: None,
            blur_state: None,
            custom_shader_state: None,
            vector_cache: GpuVectorCache::default(),
            uniform_buf,
            bind_group,
            atlas,
            font_generation: 0,
            image_atlas,
            rgba_glyph_cache: HashMap::new(),
            rgba_glyph_gen: 0,
            instance_buf,
            instance_capacity: initial_cap,
            quads: Vec::with_capacity(initial_cap),
            ops: Vec::with_capacity(16),
            scratch_glyphs: Vec::with_capacity(64),
            scratch_bgs: Vec::with_capacity(16),
            scratch_decs: Vec::with_capacity(16),
            clip_stack: Vec::with_capacity(16),
        }
    }

    fn rebuild_bind_group(&mut self) {
        self.bind_group = create_core_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.uniform_buf,
            &self.atlas.view,
            &self.atlas_sampler,
            &self.image_atlas.view,
            &self.image_sampler,
        );
    }

    fn ensure_subpixel_pipelines(&mut self) {
        if self.subpixel_pipelines.is_some() {
            return;
        }
        let instance_layout = quad_instance_layout();
        let subpixel_mul = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("uicraft-runtime-subpixel-mul"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(instance_layout.clone())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some("fs_subpixel_mul"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.target_format,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::OneMinusSrc,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::OVER,
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        let subpixel_add = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("uicraft-runtime-subpixel-add"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(instance_layout)],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some("fs_subpixel_add"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.target_format,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::OVER,
                        }),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        self.subpixel_pipelines = Some((subpixel_mul, subpixel_add));
    }

    #[inline]
    fn push_rounded_shape(
        &mut self,
        region: DamageRect,
        shape: RasterRoundedRect,
        color: Color,
        clip: RasterClip,
    ) {
        let bounds = shape.paint_bounds();
        let pad = shape.aa_outset;
        self.push_quad(
            region,
            BatchPipeline::Main,
            GpuQuad {
                pos_size: [
                    bounds[0],
                    bounds[1],
                    shape.outer.width as f32 + 2.0 * pad,
                    shape.outer.height as f32 + 2.0 * pad,
                ],
                clip_rect: if clip.radius > 0.0 {
                    clip.bounds
                } else {
                    clip.bounds.map(f32::round)
                },
                color: color.to_f32_rgba(),
                uv_rect: [0.0; 4],
                params: [
                    shape.radius,
                    shape.width,
                    pad,
                    if shape.width > 0.0 { 1.0 } else { 0.0 },
                ],
                color2: [0.0; 4],
                clip_extra: [clip.radius, 0.0, 0.0, 0.0],
                rounded_clip: clip.rounded_bounds,
            },
        );
    }

    fn push_quad(&mut self, region: DamageRect, pipeline: BatchPipeline, quad: GpuQuad) {
        let idx = self.quads.len() as u32;
        self.quads.push(quad);
        if let Some(RenderOp::Draw {
            region: last_reg,
            pipe: last_pipe,
            range,
        }) = self.ops.last_mut()
            && *last_reg == region
            && *last_pipe == pipeline
            && range.end == idx
        {
            range.end = idx + 1;
            return;
        }
        self.ops.push(RenderOp::Draw {
            region,
            pipe: pipeline,
            range: idx..(idx + 1),
        });
    }

    fn resolve_rgba_glyph(
        &mut self,
        text_engine: &mut TextEngine,
        key: CacheKey,
        subpixel: SubpixelMode,
    ) -> Option<RgbaGlyphEntry> {
        if self.rgba_glyph_gen != self.image_atlas.generation {
            self.rgba_glyph_cache.clear();
            self.rgba_glyph_gen = self.image_atlas.generation;
        }
        if let Some(cached) = self.rgba_glyph_cache.get(&(key, subpixel)) {
            return *cached;
        }
        let Some(bmp) = text_engine.rasterize_glyph_with_mode(key, subpixel) else {
            self.rgba_glyph_cache.insert((key, subpixel), None);
            return None;
        };
        let entry = match bmp.content {
            GlyphContent::ColorRgba | GlyphContent::SubpixelRgb => {
                let prev_gen = self.image_atlas.generation;
                let (uploaded, resized) = self.image_atlas.upload_rgba_exact(
                    &self.device,
                    &self.queue,
                    bmp.width,
                    bmp.height,
                    &bmp.data,
                );
                if resized {
                    self.rebuild_bind_group();
                }
                if self.image_atlas.generation != prev_gen {
                    self.rgba_glyph_cache.clear();
                    self.rgba_glyph_gen = self.image_atlas.generation;
                }
                uploaded.map(|uv| RgbaGlyphEntry {
                    u0: uv.u0,
                    v0: uv.v0,
                    u1: uv.u1,
                    v1: uv.v1,
                    width: bmp.width as f32,
                    height: bmp.height as f32,
                    left: bmp.left as f32,
                    top: bmp.top as f32,
                    content: bmp.content,
                })
            }
            GlyphContent::AlphaMask => None,
        };
        self.rgba_glyph_cache.insert((key, subpixel), entry);
        entry
    }

    /// Phát toàn bộ quad (nền highlight, glyph Alpha/Color Emoji/Subpixel LCD, gạch chân/gạch ngang)
    /// cho một `ShapedLayout` đã sao chép vào các bộ đệm `scratch_*`.
    #[allow(clippy::too_many_arguments)]
    fn emit_scratch_layout(
        &mut self,
        region: DamageRect,
        origin_x: f32,
        origin_y: f32,
        clip: RasterClip,
        text_engine: &mut TextEngine,
    ) {
        let active_clip = snap_text_clip(clip.bounds);
        let active_clip_radius = clip.radius;
        let rounded_clip = snap_text_clip(clip.rounded_bounds);
        for i in 0..self.scratch_bgs.len() {
            let bg = self.scratch_bgs[i];
            self.push_quad(
                region,
                BatchPipeline::Main,
                GpuQuad {
                    pos_size: [
                        origin_x + bg.rel_x,
                        origin_y + bg.rel_y,
                        bg.width,
                        bg.height,
                    ],
                    clip_rect: active_clip,
                    color: bg.color.to_f32_rgba(),
                    uv_rect: [0.0; 4],
                    params: [0.0, 0.0, 0.0, 0.0],
                    color2: [0.0; 4],
                    clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                    rounded_clip,
                },
            );
        }

        let (glyph_x, phase) = SubpixelBin::new(origin_x);
        let glyph_x = glyph_x as f32;
        for i in 0..self.scratch_glyphs.len() {
            let g = self.scratch_glyphs[i].with_x_phase(phase);
            let rgba = [
                g.rgb.0 as f32 / 255.0,
                g.rgb.1 as f32 / 255.0,
                g.rgb.2 as f32 / 255.0,
                1.0,
            ];

            if g.subpixel != SubpixelMode::None {
                if let Some(entry) = self.resolve_rgba_glyph(text_engine, g.cache_key, g.subpixel) {
                    let (pipe, color, mode) = match entry.content {
                        GlyphContent::ColorRgba => (BatchPipeline::Main, [1.0, 1.0, 1.0, 1.0], 6.0),
                        GlyphContent::SubpixelRgb => (BatchPipeline::Subpixel, rgba, 7.0),
                        GlyphContent::AlphaMask => continue,
                    };
                    self.push_quad(
                        region,
                        pipe,
                        GpuQuad {
                            pos_size: [
                                glyph_x + g.rel_x as f32 + entry.left,
                                origin_y + g.rel_y as f32 - entry.top,
                                entry.width,
                                entry.height,
                            ],
                            clip_rect: active_clip,
                            color,
                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                            params: [0.0, 0.0, 0.0, mode],
                            color2: [0.0; 4],
                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                            rounded_clip,
                        },
                    );
                }
                continue;
            }

            // Đường nóng chuẩn (SubpixelMode::None): kiểm tra AlphaMask cache trước,
            // nếu là Color Emoji thì tự động đưa qua `ImageAtlas` Mode 6.0 nguyên màu!
            if let Some(cached_alpha) = self.atlas.get_cached(g.cache_key) {
                if let Some(entry) = cached_alpha {
                    self.push_quad(
                        region,
                        BatchPipeline::Main,
                        GpuQuad {
                            pos_size: [
                                glyph_x + g.rel_x as f32 + entry.left,
                                origin_y + g.rel_y as f32 - entry.top,
                                entry.width,
                                entry.height,
                            ],
                            clip_rect: active_clip,
                            color: rgba,
                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                            params: grayscale_glyph_params(g.rgb),
                            color2: [0.0; 4],
                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                            rounded_clip,
                        },
                    );
                }
                continue;
            }

            if self.rgba_glyph_gen != self.image_atlas.generation {
                self.rgba_glyph_cache.clear();
                self.rgba_glyph_gen = self.image_atlas.generation;
            }
            if let Some(cached_rgba) = self
                .rgba_glyph_cache
                .get(&(g.cache_key, SubpixelMode::None))
            {
                if let Some(entry) = *cached_rgba {
                    let (pipe, color, mode) = match entry.content {
                        GlyphContent::ColorRgba => (BatchPipeline::Main, [1.0, 1.0, 1.0, 1.0], 6.0),
                        GlyphContent::SubpixelRgb => (BatchPipeline::Subpixel, rgba, 7.0),
                        GlyphContent::AlphaMask => continue,
                    };
                    self.push_quad(
                        region,
                        pipe,
                        GpuQuad {
                            pos_size: [
                                glyph_x + g.rel_x as f32 + entry.left,
                                origin_y + g.rel_y as f32 - entry.top,
                                entry.width,
                                entry.height,
                            ],
                            clip_rect: active_clip,
                            color,
                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                            params: [0.0, 0.0, 0.0, mode],
                            color2: [0.0; 4],
                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                            rounded_clip,
                        },
                    );
                }
                continue;
            }

            let Some(bmp) = text_engine.rasterize_glyph(g.cache_key) else {
                self.atlas.insert_empty(g.cache_key);
                continue;
            };
            match bmp.content {
                GlyphContent::AlphaMask => {
                    if let Some(entry) =
                        self.atlas
                            .get_or_upload_alpha(&self.queue, g.cache_key, &bmp)
                    {
                        self.push_quad(
                            region,
                            BatchPipeline::Main,
                            GpuQuad {
                                pos_size: [
                                    glyph_x + g.rel_x as f32 + entry.left,
                                    origin_y + g.rel_y as f32 - entry.top,
                                    entry.width,
                                    entry.height,
                                ],
                                clip_rect: active_clip,
                                color: rgba,
                                uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                params: grayscale_glyph_params(g.rgb),
                                color2: [0.0; 4],
                                clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                rounded_clip,
                            },
                        );
                    }
                }
                GlyphContent::ColorRgba | GlyphContent::SubpixelRgb => {
                    let prev_gen = self.image_atlas.generation;
                    let (uploaded, resized) = self.image_atlas.upload_rgba_exact(
                        &self.device,
                        &self.queue,
                        bmp.width,
                        bmp.height,
                        &bmp.data,
                    );
                    if resized {
                        self.rebuild_bind_group();
                    }
                    if self.image_atlas.generation != prev_gen {
                        self.rgba_glyph_cache.clear();
                        self.rgba_glyph_gen = self.image_atlas.generation;
                    }
                    let entry = uploaded.map(|uv| RgbaGlyphEntry {
                        u0: uv.u0,
                        v0: uv.v0,
                        u1: uv.u1,
                        v1: uv.v1,
                        width: bmp.width as f32,
                        height: bmp.height as f32,
                        left: bmp.left as f32,
                        top: bmp.top as f32,
                        content: bmp.content,
                    });
                    self.rgba_glyph_cache
                        .insert((g.cache_key, SubpixelMode::None), entry);
                    if let Some(entry) = entry {
                        let (pipe, color, mode) = match entry.content {
                            GlyphContent::ColorRgba => {
                                (BatchPipeline::Main, [1.0, 1.0, 1.0, 1.0], 6.0)
                            }
                            GlyphContent::SubpixelRgb => (BatchPipeline::Subpixel, rgba, 7.0),
                            GlyphContent::AlphaMask => continue,
                        };
                        self.push_quad(
                            region,
                            pipe,
                            GpuQuad {
                                pos_size: [
                                    glyph_x + g.rel_x as f32 + entry.left,
                                    origin_y + g.rel_y as f32 - entry.top,
                                    entry.width,
                                    entry.height,
                                ],
                                clip_rect: active_clip,
                                color,
                                uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                params: [0.0, 0.0, 0.0, mode],
                                color2: [0.0; 4],
                                clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                rounded_clip,
                            },
                        );
                    }
                }
            }
        }

        for i in 0..self.scratch_decs.len() {
            let dec = self.scratch_decs[i];
            self.push_quad(
                region,
                BatchPipeline::Main,
                GpuQuad {
                    pos_size: [
                        origin_x + dec.rel_x,
                        origin_y + dec.rel_y,
                        dec.width,
                        dec.height,
                    ],
                    clip_rect: active_clip,
                    color: dec.color.to_f32_rgba(),
                    uv_rect: [0.0; 4],
                    params: [0.0, 0.0, 0.0, 0.0],
                    color2: [0.0; 4],
                    clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                    rounded_clip,
                },
            );
        }
    }

    /// Ghi nhận các `GpuQuad` cho 1 vùng `region` (có lọc theo `cmd_visual_bounds` nếu `partial`),
    /// đảm bảo đúng Z-order 100% (kể cả Linear/Radial Gradient & Rounded Clip Mask).
    #[allow(clippy::too_many_arguments)]
    fn emit_region_quads(
        &mut self,
        scene: &Scene,
        region: DamageRect,
        is_full_frame: bool,
        width: u32,
        height: u32,
        scale_f: f32,
        clear_rgba: [f32; 4],
        text_engine: &mut TextEngine,
    ) {
        let full_clip = [0.0, 0.0, width.max(1) as f32, height.max(1) as f32];
        let region_clip = region.to_f32_clip();

        // Trong chế độ Partial (`LoadOp::Load`), vẽ trước 1 quad Clear phủ kín `region`
        // (mở rộng +1px, bị cắt cứng bởi scissor rect) để xóa sạch pixel cũ không bị alpha chồng!
        if !is_full_frame {
            self.push_quad(
                region,
                BatchPipeline::Main,
                GpuQuad {
                    pos_size: [
                        region.x as f32 - 1.0,
                        region.y as f32 - 1.0,
                        region.width as f32 + 2.0,
                        region.height as f32 + 2.0,
                    ],
                    clip_rect: region_clip,
                    color: clear_rgba,
                    uv_rect: [0.0; 4],
                    params: [0.0, 0.0, 0.0, 0.0],
                    color2: [0.0; 4],
                    clip_extra: [0.0; 4],
                    rounded_clip: [0.0; 4],
                },
            );
        }

        self.clip_stack.clear();
        let root_clip = RasterClip::root(full_clip);
        self.clip_stack.push(root_clip);
        for cmd in scene.commands() {
            match cmd {
                DrawCmd::Clear { .. } => {}
                DrawCmd::PushClip { rect } => {
                    let parent = *self.clip_stack.last().unwrap_or(&root_clip);
                    self.clip_stack.push(parent.push(*rect, 0.0, scale_f));
                }
                DrawCmd::PushRoundedClip { rect, radius } => {
                    let parent = *self.clip_stack.last().unwrap_or(&root_clip);
                    self.clip_stack.push(parent.push(*rect, *radius, scale_f));
                }
                DrawCmd::PopClip => {
                    if self.clip_stack.len() > 1 {
                        self.clip_stack.pop();
                    }
                }
                _ => {
                    let clip = *self.clip_stack.last().unwrap_or(&root_clip);
                    let active_clip = clip.bounds;
                    let active_clip_radius = clip.radius;
                    let rounded_clip = clip.rounded_bounds;
                    let cull_clip = if is_full_frame {
                        active_clip
                    } else {
                        intersect_clip(active_clip, region_clip)
                    };
                    // Luôn cắt bỏ các node ngoài viewport/clip TRƯỚC khi shape text & upload glyph
                    // (cả Full Frame lẫn Partial Frame -> tăng tốc ~6× trên scene 2,000+ node!).
                    if cmd_visual_bounds(cmd, scale_f, cull_clip).is_none()
                        && text_visual_bounds(cmd, scale_f, cull_clip, text_engine).is_none()
                    {
                        continue;
                    }

                    // Giữ nguyên `active_clip` (vì phần cứng `set_scissor_rect(region)` đã cắt cứng theo
                    // `region`) để Rounded Clip SDF luôn tính từ đúng tâm/kích thước clip gốc -> khớp 100%!
                    match cmd {
                        DrawCmd::FillRoundedRect {
                            rect,
                            radius,
                            color,
                        } => {
                            if let Some(circle) =
                                RasterRoundedRect::filled_circle(*rect, *radius, scale_f)
                            {
                                self.push_rounded_shape(region, circle, *color, clip);
                                continue;
                            }
                            if rect.width <= 0.0 || rect.height <= 0.0 {
                                continue;
                            }
                            self.push_quad(
                                region,
                                BatchPipeline::Main,
                                GpuQuad {
                                    pos_size: [
                                        rect.x as f32 * scale_f,
                                        rect.y as f32 * scale_f,
                                        rect.width as f32 * scale_f,
                                        rect.height as f32 * scale_f,
                                    ],
                                    clip_rect: active_clip,
                                    color: color.to_f32_rgba(),
                                    uv_rect: [0.0; 4],
                                    params: [*radius * scale_f, 0.0, 0.0, 0.0],
                                    color2: [0.0; 4],
                                    clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                    rounded_clip,
                                },
                            );
                        }
                        DrawCmd::FillLinearGradient {
                            rect,
                            radius,
                            angle_rad,
                            start_color,
                            end_color,
                        } => {
                            if rect.width <= 0.0 || rect.height <= 0.0 {
                                continue;
                            }
                            self.push_quad(
                                region,
                                BatchPipeline::Main,
                                GpuQuad {
                                    pos_size: [
                                        rect.x as f32 * scale_f,
                                        rect.y as f32 * scale_f,
                                        rect.width as f32 * scale_f,
                                        rect.height as f32 * scale_f,
                                    ],
                                    clip_rect: active_clip,
                                    color: start_color.to_f32_rgba(),
                                    uv_rect: [0.0; 4],
                                    params: [*radius * scale_f, 0.0, 0.0, 4.0],
                                    color2: end_color.to_f32_rgba(),
                                    clip_extra: [
                                        active_clip_radius,
                                        angle_rad.cos(),
                                        angle_rad.sin(),
                                        0.0,
                                    ],
                                    rounded_clip,
                                },
                            );
                        }
                        DrawCmd::FillRadialGradient {
                            rect,
                            radius,
                            center,
                            start_color,
                            end_color,
                        } => {
                            if rect.width <= 0.0 || rect.height <= 0.0 {
                                continue;
                            }
                            self.push_quad(
                                region,
                                BatchPipeline::Main,
                                GpuQuad {
                                    pos_size: [
                                        rect.x as f32 * scale_f,
                                        rect.y as f32 * scale_f,
                                        rect.width as f32 * scale_f,
                                        rect.height as f32 * scale_f,
                                    ],
                                    clip_rect: active_clip,
                                    color: start_color.to_f32_rgba(),
                                    uv_rect: [0.0; 4],
                                    params: [*radius * scale_f, 0.0, 0.0, 5.0],
                                    color2: end_color.to_f32_rgba(),
                                    clip_extra: [active_clip_radius, center[0], center[1], 0.0],
                                    rounded_clip,
                                },
                            );
                        }
                        DrawCmd::StrokeRoundedRect {
                            rect,
                            radius,
                            width: stroke_w,
                            color,
                        } => {
                            if let Some(border) =
                                RasterRoundedRect::stroke(*rect, *radius, *stroke_w, scale_f)
                            {
                                self.push_rounded_shape(region, border, *color, clip);
                            }
                        }
                        DrawCmd::BoxShadow {
                            rect,
                            radius,
                            blur,
                            offset_x,
                            offset_y,
                            color,
                        } => {
                            let blur_px = blur.max(1.0) * scale_f;
                            self.push_quad(
                                region,
                                BatchPipeline::Main,
                                GpuQuad {
                                    pos_size: [
                                        (rect.x as f32 + *offset_x) * scale_f - blur_px,
                                        (rect.y as f32 + *offset_y) * scale_f - blur_px,
                                        rect.width as f32 * scale_f + blur_px * 2.0,
                                        rect.height as f32 * scale_f + blur_px * 2.0,
                                    ],
                                    clip_rect: active_clip,
                                    color: color.to_f32_rgba(),
                                    uv_rect: [0.0; 4],
                                    params: [*radius * scale_f, 0.0, blur_px, 2.0],
                                    color2: [0.0; 4],
                                    clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                    rounded_clip,
                                },
                            );
                        }
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } => {
                            let shaped =
                                text_engine.layout_single(*rect, text, *style, *align, scale_f);
                            self.scratch_bgs.clear();
                            self.scratch_bgs.extend_from_slice(&shaped.backgrounds);
                            self.scratch_glyphs.clear();
                            self.scratch_glyphs.extend_from_slice(&shaped.glyphs);
                            self.scratch_decs.clear();
                            self.scratch_decs.extend_from_slice(&shaped.decorations);
                            let [origin_x, origin_y] = text_origin_px(*rect, *align, scale_f);
                            self.emit_scratch_layout(region, origin_x, origin_y, clip, text_engine);
                        }
                        DrawCmd::DrawRichText {
                            rect,
                            runs,
                            align,
                            overflow,
                        } => {
                            if runs.is_empty() {
                                continue;
                            }
                            let shaped =
                                text_engine.layout_rich(*rect, runs, *align, *overflow, scale_f);
                            self.scratch_bgs.clear();
                            self.scratch_bgs.extend_from_slice(&shaped.backgrounds);
                            self.scratch_glyphs.clear();
                            self.scratch_glyphs.extend_from_slice(&shaped.glyphs);
                            self.scratch_decs.clear();
                            self.scratch_decs.extend_from_slice(&shaped.decorations);
                            let [origin_x, origin_y] = text_origin_px(*rect, *align, scale_f);
                            self.emit_scratch_layout(region, origin_x, origin_y, clip, text_engine);
                        }
                        DrawCmd::DrawImage {
                            rect,
                            image,
                            radius,
                            tint,
                        } => {
                            let (uploaded, resized) =
                                self.image_atlas
                                    .get_or_upload(&self.device, &self.queue, image);
                            if resized {
                                self.rebuild_bind_group();
                            }
                            if let Some(entry) = uploaded {
                                self.push_quad(
                                    region,
                                    BatchPipeline::Main,
                                    GpuQuad {
                                        pos_size: [
                                            rect.x as f32 * scale_f,
                                            rect.y as f32 * scale_f,
                                            rect.width as f32 * scale_f,
                                            rect.height as f32 * scale_f,
                                        ],
                                        clip_rect: active_clip,
                                        color: tint.to_f32_rgba(),
                                        uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                        params: [*radius * scale_f, 0.0, 0.0, 6.0],
                                        color2: [0.0; 4],
                                        clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                        rounded_clip,
                                    },
                                );
                            }
                        }
                        DrawCmd::BackdropBlur {
                            rect,
                            radius,
                            blur_radius,
                            tint,
                        } => {
                            if rect.width <= 0.0 || rect.height <= 0.0 {
                                continue;
                            }
                            self.ops.push(RenderOp::BackdropBlur(BlurOp {
                                region,
                                rect_px: [
                                    rect.x as f32 * scale_f,
                                    rect.y as f32 * scale_f,
                                    rect.width as f32 * scale_f,
                                    rect.height as f32 * scale_f,
                                ],
                                radius_px: radius.max(0.0) * scale_f,
                                blur_radius_px: blur_radius.max(0.0) * scale_f,
                                tint: tint.to_f32_rgba(),
                                clip_rect: active_clip,
                                clip_radius: active_clip_radius,
                                rounded_clip,
                            }));
                        }
                        DrawCmd::FillPath {
                            path,
                            fill_rule,
                            color,
                        } => {
                            if let Some(cached) = self
                                .vector_cache
                                .get_or_rasterize_fill(path, *fill_rule, *color, scale_f)
                                .cloned()
                            {
                                let (uploaded, resized) = self.image_atlas.get_or_upload(
                                    &self.device,
                                    &self.queue,
                                    &cached.image,
                                );
                                if resized {
                                    self.rebuild_bind_group();
                                }
                                if let Some(entry) = uploaded {
                                    self.push_quad(
                                        region,
                                        BatchPipeline::Main,
                                        GpuQuad {
                                            pos_size: [
                                                cached.offset_x,
                                                cached.offset_y,
                                                cached.image.width() as f32,
                                                cached.image.height() as f32,
                                            ],
                                            clip_rect: active_clip,
                                            color: [1.0, 1.0, 1.0, 1.0],
                                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                            params: [0.0, 0.0, 0.0, 6.0],
                                            color2: [0.0; 4],
                                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                            rounded_clip,
                                        },
                                    );
                                }
                            }
                        }
                        DrawCmd::StrokePath {
                            path,
                            stroke,
                            color,
                        } => {
                            if let Some(cached) = self
                                .vector_cache
                                .get_or_rasterize_stroke(path, stroke, *color, scale_f)
                                .cloned()
                            {
                                let (uploaded, resized) = self.image_atlas.get_or_upload(
                                    &self.device,
                                    &self.queue,
                                    &cached.image,
                                );
                                if resized {
                                    self.rebuild_bind_group();
                                }
                                if let Some(entry) = uploaded {
                                    self.push_quad(
                                        region,
                                        BatchPipeline::Main,
                                        GpuQuad {
                                            pos_size: [
                                                cached.offset_x,
                                                cached.offset_y,
                                                cached.image.width() as f32,
                                                cached.image.height() as f32,
                                            ],
                                            clip_rect: active_clip,
                                            color: [1.0, 1.0, 1.0, 1.0],
                                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                            params: [0.0, 0.0, 0.0, 6.0],
                                            color2: [0.0; 4],
                                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                            rounded_clip,
                                        },
                                    );
                                }
                            }
                        }
                        DrawCmd::DrawSvg { rect, icon, color } => {
                            let w_px = (rect.width as f32 * scale_f).round().max(1.0) as u32;
                            let h_px = (rect.height as f32 * scale_f).round().max(1.0) as u32;
                            if let Some(cached) = self
                                .vector_cache
                                .get_or_rasterize_svg(icon, w_px, h_px, *color)
                                .cloned()
                            {
                                let (uploaded, resized) = self.image_atlas.get_or_upload(
                                    &self.device,
                                    &self.queue,
                                    &cached.image,
                                );
                                if resized {
                                    self.rebuild_bind_group();
                                }
                                if let Some(entry) = uploaded {
                                    self.push_quad(
                                        region,
                                        BatchPipeline::Main,
                                        GpuQuad {
                                            pos_size: [
                                                rect.x as f32 * scale_f,
                                                rect.y as f32 * scale_f,
                                                rect.width as f32 * scale_f,
                                                rect.height as f32 * scale_f,
                                            ],
                                            clip_rect: active_clip,
                                            color: [1.0, 1.0, 1.0, 1.0],
                                            uv_rect: [entry.u0, entry.v0, entry.u1, entry.v1],
                                            params: [0.0, 0.0, 0.0, 6.0],
                                            color2: [0.0; 4],
                                            clip_extra: [active_clip_radius, 0.0, 0.0, 0.0],
                                            rounded_clip,
                                        },
                                    );
                                }
                            }
                        }
                        DrawCmd::CustomShader {
                            rect,
                            radius,
                            shader_id,
                            wgsl_body,
                            uniforms,
                            ..
                        } => {
                            if rect.width <= 0.0 || rect.height <= 0.0 {
                                continue;
                            }
                            let mut packed = [[0.0f32; 4]; 16];
                            for (dst, src) in packed.iter_mut().zip(uniforms.iter()) {
                                *dst = *src;
                            }
                            self.ops
                                .push(RenderOp::CustomShader(Box::new(CustomShaderOp {
                                    region,
                                    shader_id: *shader_id,
                                    wgsl_body: wgsl_body.clone(),
                                    rect_px: [
                                        rect.x as f32 * scale_f,
                                        rect.y as f32 * scale_f,
                                        rect.width as f32 * scale_f,
                                        rect.height as f32 * scale_f,
                                    ],
                                    radius_px: radius.max(0.0) * scale_f,
                                    scale: scale_f,
                                    clip_rect: active_clip,
                                    clip_radius: active_clip_radius,
                                    rounded_clip,
                                    uniforms: packed,
                                })));
                        }
                        DrawCmd::Clear { .. }
                        | DrawCmd::PushClip { .. }
                        | DrawCmd::PushRoundedClip { .. }
                        | DrawCmd::PopClip => {}
                    }
                }
            }
        }
    }

    /// Encode render pass (hỗ trợ cả Full `LoadOp::Clear` lẫn Partial `LoadOp::Load` + scissor)
    /// vào `encoder`. Trả về số `GpuQuad` đã gửi lên GPU.
    #[allow(clippy::too_many_arguments)]
    fn encode_scene(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target_tex: Option<&wgpu::Texture>,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        scale: f64,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
    ) -> usize {
        if damage.is_none() {
            return 0;
        }

        // Cosmic Text's font IDs are local to a font database.
        let font_generation = text_engine.font_generation();
        if self.font_generation != font_generation {
            self.atlas.reset();
            self.rgba_glyph_cache.clear();
            self.font_generation = font_generation;
        }

        let scale_f = scale as f32;
        // Keep the pixel-to-clip transform stable while reusing the backing
        // texture. A different floating-point viewport can change AA coverage
        // even for draw commands at identical pixel coordinates.
        let (render_width, render_height) = target_tex
            .map(|tex| (tex.width(), tex.height()))
            .unwrap_or((width, height));
        let pw = render_width.max(1) as f32;
        let ph = render_height.max(1) as f32;

        let mut clear_color = wgpu::Color {
            r: 9.0 / 255.0,
            g: 9.0 / 255.0,
            b: 11.0 / 255.0,
            a: 1.0,
        };
        for cmd in scene.commands() {
            if let DrawCmd::Clear { r, g, b } = *cmd {
                clear_color = wgpu::Color {
                    r: r as f64 / 255.0,
                    g: g as f64 / 255.0,
                    b: b as f64 / 255.0,
                    a: 1.0,
                };
            }
        }
        let clear_rgba = [
            clear_color.r as f32,
            clear_color.g as f32,
            clear_color.b as f32,
            1.0,
        ];

        self.quads.clear();
        self.ops.clear();

        let is_full = match damage {
            DamageReport::None => return 0,
            DamageReport::Full => {
                let full_rect = DamageRect::new(0, 0, width.max(1), height.max(1));
                self.emit_region_quads(
                    scene,
                    full_rect,
                    true,
                    width,
                    height,
                    scale_f,
                    clear_rgba,
                    text_engine,
                );
                true
            }
            DamageReport::Partial(rects) => {
                for &dmg in rects {
                    self.emit_region_quads(
                        scene,
                        dmg,
                        false,
                        width,
                        height,
                        scale_f,
                        clear_rgba,
                        text_engine,
                    );
                }
                false
            }
        };

        let quad_count = self.quads.len();
        if quad_count > self.instance_capacity {
            self.instance_capacity = quad_count.next_power_of_two();
            self.instance_buf = create_instance_buffer(&self.device, self.instance_capacity);
        }

        let uniforms = Uniforms {
            viewport: [pw, ph],
            _pad: [0.0; 2],
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        if quad_count > 0 {
            self.queue
                .write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(&self.quads));
        }

        if self.ops.iter().any(|op| {
            matches!(
                op,
                RenderOp::Draw {
                    pipe: BatchPipeline::Subpixel,
                    ..
                }
            )
        }) {
            self.ensure_subpixel_pipelines();
        }

        let mut cleared = !is_full;
        let total_ops = self.ops.len();
        let mut cursor = 0usize;

        // Nếu không có op nào nhưng is_full, vẫn phải clear màn hình!
        if total_ops == 0 && !cleared {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("uicraft-runtime-clear-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            return 0;
        }

        while cursor < total_ops {
            if let RenderOp::BackdropBlur(blur_op) = self.ops[cursor] {
                if !cleared {
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("uicraft-runtime-pre-blur-clear"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(clear_color),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    cleared = true;
                }
                if let Some(tex) = target_tex {
                    let blur_state = self
                        .blur_state
                        .get_or_insert_with(|| GpuBlurState::new(&self.device, self.target_format));
                    blur_state.execute(
                        &self.device,
                        &self.queue,
                        encoder,
                        tex,
                        view,
                        width,
                        height,
                        blur_op,
                    );
                }
                cursor += 1;
                continue;
            }

            if let RenderOp::CustomShader(ref shader_op) = self.ops[cursor] {
                if !cleared {
                    let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("uicraft-runtime-pre-shader-clear"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(clear_color),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    cleared = true;
                }
                let sh_state = self.custom_shader_state.get_or_insert_with(|| {
                    GpuCustomShaderState::new(&self.device, self.target_format)
                });
                sh_state.execute(
                    &self.device,
                    &self.queue,
                    encoder,
                    view,
                    width,
                    height,
                    shader_op,
                );
                cursor += 1;
                continue;
            }

            let start = cursor;
            while cursor < total_ops && matches!(self.ops[cursor], RenderOp::Draw { .. }) {
                cursor += 1;
            }
            let load_op = if !cleared {
                cleared = true;
                wgpu::LoadOp::Clear(clear_color)
            } else {
                wgpu::LoadOp::Load
            };

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("uicraft-runtime-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: load_op,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instance_buf.slice(..));
            let mut current_pipe: Option<BatchPipeline> = None;
            for op in &self.ops[start..cursor] {
                if let RenderOp::Draw {
                    region: rect,
                    pipe,
                    range,
                } = op
                {
                    pass.set_scissor_rect(rect.x, rect.y, rect.width, rect.height);
                    match pipe {
                        BatchPipeline::Main => {
                            if current_pipe != Some(BatchPipeline::Main) {
                                pass.set_pipeline(&self.pipeline);
                                current_pipe = Some(BatchPipeline::Main);
                            }
                            pass.draw(0..6, range.clone());
                        }
                        BatchPipeline::Subpixel => {
                            if let Some((ref mul_pipe, ref add_pipe)) = self.subpixel_pipelines {
                                pass.set_pipeline(mul_pipe);
                                pass.draw(0..6, range.clone());
                                pass.set_pipeline(add_pipe);
                                pass.draw(0..6, range.clone());
                                current_pipe = None;
                            }
                        }
                    }
                }
            }
        }

        quad_count
    }
}

fn create_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uicraft-runtime-quad-instances"),
        size: (capacity * std::mem::size_of::<GpuQuad>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_backing_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("uicraft-runtime-persistent-backing"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn resize_backing_texture(
    core: &GpuCore,
    texture: &mut wgpu::Texture,
    view: &mut wgpu::TextureView,
    next: (u32, u32),
) -> bool {
    let limit = core.device.limits().max_texture_dimension_2d;
    let capacity = |allocated: u32, required: u32| {
        if allocated < required {
            (allocated + allocated / 8).max(required).min(limit)
        } else if allocated > required.saturating_mul(2) {
            required
        } else {
            allocated
        }
    };
    let width = capacity(texture.width(), next.0);
    let height = capacity(texture.height(), next.1);
    if (width, height) == (texture.width(), texture.height()) {
        return false;
    }

    let (new_texture, new_view) =
        create_backing_texture(&core.device, width, height, core.target_format);
    *texture = new_texture;
    *view = new_view;
    true
}

/// GPU Renderer gắn trực tiếp vào cửa sổ `winit` kèm **Persistent Backing Texture**
/// để chạy Partial Rendering (`LoadOp::Load` + scissor) an toàn 100% trên mọi swapchain!
pub(crate) struct GpuWindowRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    supports_copy_dst: bool,
    backing_tex: wgpu::Texture,
    backing_view: wgpu::TextureView,
    core: GpuCore,
}

fn create_primary_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

fn compact_device_descriptor() -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("uicraft-runtime-device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
    }
}

/// Chọn GPU mặc định ưu tiên **iGPU (`PowerPreference::LowPower`)** cho ứng dụng desktop UI
/// (mở nhanh, không đánh thức card rời dGPU, không lag PRIME/Optimus trên laptop 2 card,
/// và giữ trống VRAM card rời). Vẫn tôn trọng biến môi trường `WGPU_POWER_PREF=high|low|none`.
/// Nếu adapter đầu tiên không tạo được `Device`, tự động thử tiếp adapter phần cứng còn lại
/// trước khi fallback sang CPU.
fn request_preferred_adapter_and_device(
    instance: &wgpu::Instance,
    compatible_surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let primary_pref = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);
    let fallback_pref = match primary_pref {
        wgpu::PowerPreference::HighPerformance => wgpu::PowerPreference::LowPower,
        _ => wgpu::PowerPreference::HighPerformance,
    };

    let try_pref = |pref| -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: pref,
            compatible_surface,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|e| format!("request_adapter({pref:?}): {e}"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&compact_device_descriptor()))
                .map_err(|e| format!("request_device({}): {e}", adapter.get_info().name))?;
        Ok((adapter, device, queue))
    };

    match try_pref(primary_pref) {
        Ok(res) => Ok(res),
        Err(primary_err) => try_pref(fallback_pref)
            .map_err(|fallback_err| format!("{primary_err}; fallback: {fallback_err}")),
    }
}

impl GpuWindowRenderer {
    pub(crate) fn try_new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = create_primary_instance();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("create_surface: {e}"))?;

        let (adapter, device, queue) =
            request_preferred_adapter_and_device(&instance, Some(&surface))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "Surface không có texture format hỗ trợ".to_string())?;

        let supports_copy_dst = caps.usages.contains(wgpu::TextureUsages::COPY_DST);
        let usage = if supports_copy_dst {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let config = wgpu::SurfaceConfiguration {
            usage,
            format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        let (backing_tex, backing_view) = create_backing_texture(&device, width, height, format);
        let core = GpuCore::new(device, queue, format);

        Ok(Self {
            window,
            surface,
            config,
            supports_copy_dst,
            backing_tex,
            backing_view,
            core,
        })
    }

    pub(crate) fn preserves_pixels_on_resize(&self) -> bool {
        self.supports_copy_dst
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) -> bool {
        let w = width.max(1);
        let h = height.max(1);
        if self.config.width != w || self.config.height != h {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.core.device, &self.config);
            if self.supports_copy_dst {
                return resize_backing_texture(
                    &self.core,
                    &mut self.backing_tex,
                    &mut self.backing_view,
                    (w, h),
                );
            }
        }
        false
    }

    pub(crate) fn render_scene_damaged(
        &mut self,
        scale: f64,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
    ) -> Result<bool, &'static str> {
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.core.device, &self.config);
                return Err("surface outdated/lost (reconfigured)");
            }
            wgpu::CurrentSurfaceTexture::Timeout => return Err("surface timeout"),
            wgpu::CurrentSurfaceTexture::Occluded => return Ok(false),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface validation error");
            }
        };

        let mut encoder =
            self.core
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("uicraft-runtime-window-encoder"),
                });

        if self.supports_copy_dst {
            // Vẽ vào Persistent Backing Texture với Exact Damage (`LoadOp::Load` + scissor),
            // rồi DMA copy 1 phát sang swapchain -> không bao giờ lỗi triple-buffering!
            self.core.encode_scene(
                &mut encoder,
                Some(&self.backing_tex),
                &self.backing_view,
                self.config.width,
                self.config.height,
                scale,
                scene,
                damage,
                text_engine,
            );
            encoder.copy_texture_to_texture(
                self.backing_tex.as_image_copy(),
                output.texture.as_image_copy(),
                wgpu::Extent3d {
                    width: self.config.width,
                    height: self.config.height,
                    depth_or_array_layers: 1,
                },
            );
        } else {
            // Fallback an toàn nếu surface hiếm không hỗ trợ COPY_DST: vẽ Full trực tiếp lên swapchain.
            let view = output
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            self.core.encode_scene(
                &mut encoder,
                None,
                &view,
                self.config.width,
                self.config.height,
                scale,
                scene,
                &DamageReport::Full,
                text_engine,
            );
        }

        self.core.queue.submit(Some(encoder.finish()));
        self.window.pre_present_notify();
        self.core.queue.present(output);
        Ok(true)
    }
}

/// GPU Offscreen Renderer (Persistent target texture) — dùng cho benchmark GPU thật & test pixel-exact!
pub struct GpuOffscreenRenderer {
    width: u32,
    height: u32,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    adapter_name: String,
    backing_replaced: bool,
    core: GpuCore,
}

impl GpuOffscreenRenderer {
    pub fn try_new(width: u32, height: u32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        let instance = create_primary_instance();
        let (adapter, device, queue) = match request_preferred_adapter_and_device(&instance, None) {
            Ok(res) => res,
            Err(_) => {
                let fallback =
                    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
                request_preferred_adapter_and_device(&fallback, None)?
            }
        };

        let adapter_name = format!(
            "{} ({:?})",
            adapter.get_info().name,
            adapter.get_info().backend
        );

        let format = wgpu::TextureFormat::Rgba8Unorm;
        let (target, target_view) = create_backing_texture(&device, w, h, format);
        let core = GpuCore::new(device, queue, format);

        Ok(Self {
            width: w,
            height: h,
            target,
            target_view,
            adapter_name,
            backing_replaced: false,
            core,
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Resize the viewport, retaining overlapping pixels when the backing fits.
    /// The next render repaints the whole viewport if the backing was replaced.
    /// Returns false if either dimension exceeds the device limit.
    pub fn resize_preserving_pixels(&mut self, width: u32, height: u32) -> bool {
        let size = (width.max(1), height.max(1));
        let limit = self.core.device.limits().max_texture_dimension_2d;
        if size.0 > limit || size.1 > limit {
            return false;
        }
        self.backing_replaced |=
            resize_backing_texture(&self.core, &mut self.target, &mut self.target_view, size);
        (self.width, self.height) = size;
        true
    }

    /// Vẽ toàn bộ [`Scene`] lên offscreen GPU texture và đồng bộ chờ GPU xong.
    pub fn render_scene(
        &mut self,
        scene: &Scene,
        text_engine: &mut TextEngine,
        scale: f64,
    ) -> usize {
        self.render_scene_damaged(scene, &DamageReport::Full, text_engine, scale)
    }

    /// Vẽ [`Scene`] lên offscreen GPU texture theo [`DamageReport`] (`LoadOp::Load` + scissor).
    /// Trả về số `GpuQuad` thực tế đã vẽ (0 nếu `DamageReport::None`).
    pub fn render_scene_damaged(
        &mut self,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
        scale: f64,
    ) -> usize {
        let damage = if std::mem::take(&mut self.backing_replaced) {
            &DamageReport::Full
        } else {
            damage
        };
        if damage.is_none() {
            return 0;
        }
        let mut encoder =
            self.core
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("uicraft-runtime-offscreen-encoder"),
                });
        let quads = self.core.encode_scene(
            &mut encoder,
            Some(&self.target),
            &self.target_view,
            self.width,
            self.height,
            scale,
            scene,
            damage,
            text_engine,
        );
        self.core.queue.submit(Some(encoder.finish()));
        let _ = self.core.device.poll(wgpu::PollType::wait_indefinitely());
        quads
    }

    /// Đọc lại toàn bộ buffer RGBA8 từ GPU về CPU (dùng cho test kiểm chứng 100% pixel-exact!).
    pub fn readback_rgba(&self) -> Vec<u8> {
        let unpadded_bytes_per_row = self.width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let buf_size = (padded_bytes_per_row * self.height) as u64;

        let staging = self.core.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uicraft-runtime-readback-staging"),
            size: buf_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            self.core
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("uicraft-runtime-readback-encoder"),
                });
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.core.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.core.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("map_async recv").expect("map_async ok");

        let mapped = slice.get_mapped_range().expect("get_mapped_range ok");
        let mut out = Vec::with_capacity((unpadded_bytes_per_row * self.height) as usize);
        for row in 0..self.height as usize {
            let start = row * padded_bytes_per_row as usize;
            out.extend_from_slice(&mapped[start..start + unpadded_bytes_per_row as usize]);
        }
        drop(mapped);
        staging.unmap();
        out
    }

    /// Đọc lại khung hình GPU hiện tại và mã hóa thành ảnh PNG RGBA8 hợp lệ (thuần Rust, 0 dependency).
    pub fn encode_png(&self) -> Option<Vec<u8>> {
        let rgba = self.readback_rgba();
        crate::png::encode_png_rgba(self.width, self.height, &rgba)
    }
}
