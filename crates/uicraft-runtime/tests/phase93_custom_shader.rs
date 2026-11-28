//! Kiểm định Wave 9 — Phase 9.3: Custom WGSL GPU Fragment Shader Escape Hatch
//! 1. Biên dịch & chạy WGSL fragment shader tùy biến thật trên AMD RADV (`GpuOffscreenRenderer`),
//!    nhận uniform động `sys.user_data[0]`, cắt bo góc SDF, tôn trọng Z-order & `DamageTracker`.
//! 2. Khớp 100.00% bit-for-bit giữa Partial Damage và Full Redraw khi thay đổi uniform.
//! 3. CPU backend (`SoftwareRenderer`) fallback sạch bằng `fallback_color` không bao giờ panic.

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{Color, PaintCx, Scene, TextEngine};
#[cfg(feature = "gpu")]
use uicraft_runtime::{DamageReport, DamageTracker};

const CUSTOM_GRADIENT_WGSL: &str = r#"
fn fs_custom(in: CustomIn) -> vec4<f32> {
    let shift = sys.user_data[0].x;
    let r = clamp(in.uv.x * shift, 0.0, 1.0);
    let g = clamp(in.uv.y, 0.0, 1.0);
    let b = clamp(sys.user_data[0].y, 0.0, 1.0);
    return vec4<f32>(r, g, b, 1.0);
}
"#;

fn build_shader_scene(shift: f32, blue: f32) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 240.0,
            height: 160.0,
        },
        &mut scene,
    );
    cx.clear(10, 15, 28);

    // Khung tĩnh bên trái (không đổi giữa 2 frame)
    cx.fill_rounded_rect(
        Rect {
            x: 16.0,
            y: 20.0,
            width: 80.0,
            height: 120.0,
        },
        8.0,
        Color::from_rgb8(30, 58, 138),
    );

    // Khung Custom WGSL Shader bên phải
    cx.draw_custom_shader(
        Rect {
            x: 116.0,
            y: 20.0,
            width: 108.0,
            height: 120.0,
        },
        12.0,
        CUSTOM_GRADIENT_WGSL,
        vec![[shift, blue, 0.0, 1.0]],
        Color::from_rgb8(99, 102, 241),
    );

    scene
}

#[cfg(feature = "gpu")]
#[test]
fn custom_wgsl_shader_renders_uniforms_and_matches_partial_damage_on_gpu() {
    let Ok(mut gpu_p) = uicraft_runtime::GpuOffscreenRenderer::try_new(240, 160) else {
        eprintln!("[skip] Không có adapter GPU khả dụng.");
        return;
    };
    let mut gpu_f = uicraft_runtime::GpuOffscreenRenderer::try_new(240, 160).unwrap();
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    let s1 = build_shader_scene(1.0, 0.25);
    let d1 = tracker.diff_and_commit(&s1, 240, 160, 1.0);
    gpu_p.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let px1 = gpu_p.readback_rgba();
    // Góc phải-dưới bên trong vùng shader (x=210, y=130): uv.x ~ 0.87, uv.y ~ 0.92 -> R > 180, G > 200, B ~ 64
    let i_br = (130 * 240 + 210) * 4;
    assert!(
        px1[i_br] > 180 && px1[i_br + 1] > 200 && px1[i_br + 2] >= 50 && px1[i_br + 2] <= 80,
        "Pixel custom shader không khớp công thức WGSL: {:?}",
        &px1[i_br..i_br + 4]
    );
    // Góc bo tròn ngoài vùng SDF (x=116, y=20) phải giữ màu nền (10, 15, 28)
    let i_corner = (20 * 240 + 116) * 4;
    assert_eq!(
        (px1[i_corner], px1[i_corner + 1], px1[i_corner + 2]),
        (10, 15, 28)
    );

    // Đổi uniform -> Partial Damage chỉ bẩn đúng vùng shader và khớp 100.00% bit-for-bit với Full Redraw!
    let s2 = build_shader_scene(0.4, 0.9);
    let d2 = tracker.diff_and_commit(&s2, 240, 160, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)), "d2={d2:?}");

    gpu_p.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    gpu_f.render_scene(&s2, &mut text_f, 1.0);
    assert_eq!(
        gpu_p.readback_rgba(),
        gpu_f.readback_rgba(),
        "GPU Partial Damage cho CustomShader phải khớp 100.00% bit-for-bit với Full Redraw!"
    );
}

#[cfg(feature = "software")]
#[test]
fn custom_shader_uses_fallback_color_cleanly_on_cpu() {
    let mut sw = uicraft_runtime::SoftwareRenderer::new(240, 160).unwrap();
    let mut text = TextEngine::new();
    let scene = build_shader_scene(1.0, 0.5);
    sw.render_scene(&scene, &mut text, 1.0);
    let px = sw.pixmap().data();
    let mid = (80 * 240 + 170) * 4;
    assert_eq!((px[mid], px[mid + 1], px[mid + 2]), (99, 102, 241));
}
