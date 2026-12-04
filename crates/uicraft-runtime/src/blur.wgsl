// Dual-Pass Separable Blur + Rounded SDF Glassmorphism Composite Shader (WGSL) cho `uicraft-runtime`.
// - Pass 1 (`fs_blur`): Separable 9-tap Gaussian-weighted blur theo trục ngang hoặc dọc.
// - Pass 2 (`fs_composite`): Ghép nền đã làm mờ lên vùng bo góc SDF (`radius`) kèm phủ màu `tint`
//   và tôn trọng `clip_rect` + `clip_radius`.

struct BlurUniforms {
    viewport: vec2<f32>,
    direction: vec2<f32>,   // (1/w, 0) cho ngang; (0, 1/h) cho dọc
    rect_px: vec4<f32>,     // x, y, w, h (physical px)
    clip_rect: vec4<f32>,   // x0, y0, x1, y1 (physical px)
    rounded_clip: vec4<f32>,
    tint: vec4<f32>,        // straight RGBA [0..1]
    params: vec4<f32>,      // radius_px, blur_step_px, clip_radius_px, reserved
};

@group(0) @binding(0)
var<uniform> u: BlurUniforms;

@group(0) @binding(1)
var src_tex: texture_2d<f32>;

@group(0) @binding(2)
var src_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) frag_px: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let unit = corners[vid];
    let ndc = vec2<f32>(unit.x * 2.0 - 1.0, 1.0 - unit.y * 2.0);
    var out: VertexOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = unit;
    out.frag_px = unit * u.viewport;
    return out;
}

@vertex
fn vs_rect(@builtin(vertex_index) vid: u32) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let unit = corners[vid];
    let px = u.rect_px.xy + unit * u.rect_px.zw;
    let vp = max(u.viewport, vec2<f32>(1.0));
    let uv = px / vp;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    var out: VertexOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = uv;
    out.frag_px = px;
    return out;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - vec2<f32>(r));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_blur(in: VertexOut) -> @location(0) vec4<f32> {
    let step_uv = u.direction * u.params.y;
    let w0 = 0.2270270270;
    let w1 = 0.1945945946;
    let w2 = 0.1216216216;
    let w3 = 0.0540540541;
    let w4 = 0.0162162162;

    var acc = textureSampleLevel(src_tex, src_sampler, clamp(in.uv, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w0;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv + step_uv * 1.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w1;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv - step_uv * 1.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w1;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv + step_uv * 2.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w2;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv - step_uv * 2.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w2;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv + step_uv * 3.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w3;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv - step_uv * 3.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w3;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv + step_uv * 4.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w4;
    acc += textureSampleLevel(src_tex, src_sampler, clamp(in.uv - step_uv * 4.0, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0) * w4;
    return vec4<f32>(acc.rgb, 1.0);
}

@fragment
fn fs_composite(in: VertexOut) -> @location(0) vec4<f32> {
    if (in.frag_px.x < u.clip_rect.x || in.frag_px.x > u.clip_rect.z ||
        in.frag_px.y < u.clip_rect.y || in.frag_px.y > u.clip_rect.w) {
        discard;
    }

    var clip_cov = 1.0;
    let clip_radius = u.params.z;
    if (clip_radius > 0.0) {
        let clip_half = (u.rounded_clip.zw - u.rounded_clip.xy) * 0.5;
        let clip_center = (u.rounded_clip.xy + u.rounded_clip.zw) * 0.5;
        let clip_dist = rounded_box_sdf(in.frag_px - clip_center, clip_half, clip_radius);
        clip_cov = 1.0 - smoothstep(-0.5, 0.5, clip_dist);
        if (clip_cov <= 0.001) {
            discard;
        }
    }

    let half_size = u.rect_px.zw * 0.5;
    let center = u.rect_px.xy + half_size;
    let dist = rounded_box_sdf(in.frag_px - center, half_size, u.params.x);
    let cov = 1.0 - smoothstep(-0.5, 0.5, dist);
    let alpha = cov * clip_cov;
    if (alpha <= 0.001) {
        discard;
    }

    let blurred = textureSampleLevel(src_tex, src_sampler, clamp(in.uv, vec2<f32>(0.0005), vec2<f32>(0.9995)), 0.0).rgb;
    let tinted = mix(blurred, u.tint.rgb, u.tint.a);
    return vec4<f32>(tinted, alpha);
}
