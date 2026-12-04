// Unified Instanced SDF Quad + Glyph Atlas + Gradient + Rounded Clip Shader (WGSL) cho `ui-runtime` (`wgpu 30`).
// Một draw call duy nhất vẽ toàn bộ UI frame:
// - mode 0.0: FillRoundedRect (analytical SDF anti-aliased)
// - mode 1.0: StrokeRoundedRect (analytical SDF border)
// - mode 2.0: BoxShadow (analytical SDF soft falloff)
// - mode 3.0: Glyph from R8Unorm GPU Glyph Atlas
// - mode 4.0: FillLinearGradient (analytical SDF + linear color interpolation)
// - mode 5.0: FillRadialGradient (analytical SDF + radial color interpolation)
// - mode 6.0: DrawImage / Icon from Rgba8Unorm GPU Image Atlas (SDF rounded mask + tint)
// + Per-instance Rounded Clip Mask (clip_extra.x > 0.0) mượt anti-aliased không cần stencil buffer!

struct Uniforms {
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> uniforms: Uniforms;

@group(0) @binding(1)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(2)
var atlas_sampler: sampler;

@group(0) @binding(3)
var image_tex: texture_2d<f32>;

@group(0) @binding(4)
var image_sampler: sampler;

struct InstanceInput {
    @location(0) pos_size: vec4<f32>,   // x, y, w, h (physical px)
    @location(1) clip_rect: vec4<f32>,  // x0, y0, x1, y1 (physical px)
    @location(2) color: vec4<f32>,      // straight RGBA [0..1] (hoặc start_color)
    @location(3) uv_rect: vec4<f32>,    // u0, v0, u1, v1
    @location(4) params: vec4<f32>,     // radius, stroke_w, blur, mode
    @location(5) color2: vec4<f32>,     // end_color cho Gradient
    @location(6) clip_extra: vec4<f32>, // clip_radius_px, grad_x, grad_y, reserved
    @location(7) rounded_clip: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) frag_px: vec2<f32>,
    @location(1) local_px: vec2<f32>,
    @location(2) quad_size: vec2<f32>,
    @location(3) clip_rect: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) uv: vec2<f32>,
    @location(6) params: vec4<f32>,
    @location(7) color2: vec4<f32>,
    @location(8) clip_extra: vec4<f32>,
    @location(9) @interpolate(flat) rounded_clip: vec4<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    inst: InstanceInput,
) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let unit = corners[vid];
    let px = inst.pos_size.xy + unit * inst.pos_size.zw;

    // Pixel coords (top-left origin) -> NDC ([-1..1], top-left = (-1, 1))
    let ndc = vec2<f32>(
        (px.x / max(uniforms.viewport.x, 1.0)) * 2.0 - 1.0,
        1.0 - (px.y / max(uniforms.viewport.y, 1.0)) * 2.0,
    );

    var out: VertexOutput;
    out.clip_position = vec4<f32>(ndc, 0.0, 1.0);
    out.frag_px = px;
    out.local_px = unit * inst.pos_size.zw;
    out.quad_size = inst.pos_size.zw;
    out.clip_rect = inst.clip_rect;
    out.color = inst.color;
    out.uv = mix(inst.uv_rect.xy, inst.uv_rect.zw, unit);
    out.params = inst.params;
    out.color2 = inst.color2;
    out.clip_extra = inst.clip_extra;
    out.rounded_clip = inst.rounded_clip;
    return out;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - vec2<f32>(r));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // 1. Per-instance Rectangular Clipping
    if (in.frag_px.x < in.clip_rect.x || in.frag_px.x > in.clip_rect.z ||
        in.frag_px.y < in.clip_rect.y || in.frag_px.y > in.clip_rect.w) {
        discard;
    }

    // 2. Per-instance Rounded Clip Mask (anti-aliased SDF, 0 stencil overhead!)
    var clip_cov = 1.0;
    let clip_radius = in.clip_extra.x;
    if (clip_radius > 0.0) {
        let clip_half = (in.rounded_clip.zw - in.rounded_clip.xy) * 0.5;
        let clip_center = (in.rounded_clip.xy + in.rounded_clip.zw) * 0.5;
        let clip_dist = rounded_box_sdf(in.frag_px - clip_center, clip_half, clip_radius);
        clip_cov = 1.0 - smoothstep(-0.5, 0.5, clip_dist);
        if (clip_cov <= 0.001) {
            discard;
        }
    }

    let mode = in.params.w;

    // Mode 3: grayscale text. Match the CPU's 8-bit coverage table before clipping.
    if (mode > 2.5 && mode < 3.5) {
        let mask = textureSample(atlas_tex, atlas_sampler, in.uv).r;
        let contrast = in.params.x;
        let enhanced = mask * (1.0 + contrast) / (1.0 + mask * contrast);
        let corrected = enhanced + enhanced * (1.0 - enhanced) * (in.params.y * enhanced + in.params.z);
        let coverage = round(corrected * 255.0) / 255.0;
        let alpha = in.color.a * coverage * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(in.color.rgb, alpha);
    }

    let half_size = in.quad_size * 0.5;
    let centered = in.local_px - half_size;
    let radius = in.params.x;

    // Mode 6: Image / Icon từ Rgba8Unorm Texture Atlas (hỗ trợ bo góc SDF + tint màu)
    if (mode > 5.5) {
        let texel = textureSampleLevel(image_tex, image_sampler, in.uv, 0.0);
        let dist = rounded_box_sdf(centered, half_size, radius);
        let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
        let tinted = texel * in.color;
        let alpha = tinted.a * cov * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(tinted.rgb, alpha);
    }

    // Mode 5: Radial Gradient Rounded Rect
    if (mode > 4.5) {
        let dist = rounded_box_sdf(centered, half_size, radius);
        let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
        let norm = in.local_px / max(in.quad_size, vec2<f32>(1.0));
        let center = vec2<f32>(in.clip_extra.y, in.clip_extra.z);
        let t = clamp(length(norm - center) * 2.0, 0.0, 1.0);
        let grad_col = mix(in.color, in.color2, t);
        let alpha = grad_col.a * cov * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(grad_col.rgb, alpha);
    }

    // Mode 4: Linear Gradient Rounded Rect
    if (mode > 3.5) {
        let dist = rounded_box_sdf(centered, half_size, radius);
        let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
        let dir = vec2<f32>(in.clip_extra.y, in.clip_extra.z);
        let norm = (in.local_px / max(in.quad_size, vec2<f32>(1.0))) - vec2<f32>(0.5);
        let half_extent = 0.5 * (abs(dir.x) + abs(dir.y));
        let t = clamp(dot(norm, dir) / max(half_extent * 2.0, 0.001) + 0.5, 0.0, 1.0);
        let grad_col = mix(in.color, in.color2, t);
        let alpha = grad_col.a * cov * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(grad_col.rgb, alpha);
    }

    // Mode 2: Analytical Soft Box Shadow
    if (mode > 1.5) {
        let blur = max(in.params.z, 1.0);
        let inner_half = max(half_size - vec2<f32>(blur), vec2<f32>(0.0));
        let dist = rounded_box_sdf(centered, inner_half, radius);
        let falloff = 1.0 - smoothstep(-blur * 0.5, blur, dist);
        let alpha = in.color.a * falloff * falloff * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(in.color.rgb, alpha);
    }

    // Circular geometry keeps its fractional origin. The quad includes its AA fringe.
    let shape_half = half_size - vec2<f32>(in.params.z);
    let dist = rounded_box_sdf(centered, shape_half, radius);

    // Mode 1: Rounded Border / Stroke
    if (mode > 0.5) {
        let border_w = in.params.y;
        let outer_cov = 1.0 - smoothstep(-0.5, 0.5, dist);
        let inner_half = shape_half - vec2<f32>(border_w);
        var inner_cov = 0.0;
        if (min(inner_half.x, inner_half.y) > 0.0) {
            let inner_dist = rounded_box_sdf(centered, inner_half, max(radius - border_w, 0.0));
            inner_cov = 1.0 - smoothstep(-0.5, 0.5, inner_dist);
        }
        let ring = clamp(outer_cov - inner_cov, 0.0, 1.0);
        let alpha = in.color.a * ring * clip_cov;
        if (alpha <= 0.001) {
            discard;
        }
        return vec4<f32>(in.color.rgb, alpha);
    }

    // Mode 0: Solid Anti-Aliased Rounded Rectangle
    let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
    let alpha = in.color.a * cov * clip_cov;
    if (alpha <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}

// Subpixel LCD Anti-Aliasing (Pass 1 — Multiplicative mask):
// BlendState: src=Zero, dst=OneMinusSrc -> dst_rgb' = dst_rgb * (1 - cov_rgb * clip_cov)
@fragment
fn fs_subpixel_mul(in: VertexOutput) -> @location(0) vec4<f32> {
    if (in.frag_px.x < in.clip_rect.x || in.frag_px.x > in.clip_rect.z ||
        in.frag_px.y < in.clip_rect.y || in.frag_px.y > in.clip_rect.w) {
        discard;
    }
    var clip_cov = 1.0;
    let clip_radius = in.clip_extra.x;
    if (clip_radius > 0.0) {
        let clip_half = (in.rounded_clip.zw - in.rounded_clip.xy) * 0.5;
        let clip_center = (in.rounded_clip.xy + in.rounded_clip.zw) * 0.5;
        let clip_dist = rounded_box_sdf(in.frag_px - clip_center, clip_half, clip_radius);
        clip_cov = 1.0 - smoothstep(-0.5, 0.5, clip_dist);
        if (clip_cov <= 0.001) {
            discard;
        }
    }
    let cov = textureSampleLevel(image_tex, image_sampler, in.uv, 0.0).rgb * clip_cov;
    if (max(cov.r, max(cov.g, cov.b)) <= 0.001) {
        discard;
    }
    return vec4<f32>(cov, 0.0);
}

// Subpixel LCD Anti-Aliasing (Pass 2 — Additive foreground):
// BlendState: src=One, dst=One -> dst_rgb'' = dst_rgb' + fg_rgb * cov_rgb * clip_cov
@fragment
fn fs_subpixel_add(in: VertexOutput) -> @location(0) vec4<f32> {
    if (in.frag_px.x < in.clip_rect.x || in.frag_px.x > in.clip_rect.z ||
        in.frag_px.y < in.clip_rect.y || in.frag_px.y > in.clip_rect.w) {
        discard;
    }
    var clip_cov = 1.0;
    let clip_radius = in.clip_extra.x;
    if (clip_radius > 0.0) {
        let clip_half = (in.rounded_clip.zw - in.rounded_clip.xy) * 0.5;
        let clip_center = (in.rounded_clip.xy + in.rounded_clip.zw) * 0.5;
        let clip_dist = rounded_box_sdf(in.frag_px - clip_center, clip_half, clip_radius);
        clip_cov = 1.0 - smoothstep(-0.5, 0.5, clip_dist);
        if (clip_cov <= 0.001) {
            discard;
        }
    }
    let cov = textureSampleLevel(image_tex, image_sampler, in.uv, 0.0).rgb * clip_cov;
    if (max(cov.r, max(cov.g, cov.b)) <= 0.001) {
        discard;
    }
    return vec4<f32>(in.color.rgb * cov, 0.0);
}
