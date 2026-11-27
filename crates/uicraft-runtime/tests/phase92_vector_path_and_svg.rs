//! Kiểm định Wave 9 — Phase 9.2:
//! 1. `VectorPath` (Cubic/Quad Bézier, SVG `d="..."` gồm Arc `A/a`, `NonZero` vs `EvenOdd`, dashed `StrokeStyle`).
//! 2. `SvgIcon` (0 external deps): parse & render icon chuẩn Lucide / Geist kèm `currentColor`.
//! 3. 100.00% Exact Pixel Partial Damage trên cả CPU (`SoftwareRenderer`) và GPU (`GpuOffscreenRenderer`).
//! 4. `SvgDocument` (`feature = "svg-full"` dùng `usvg 0.49` + `resvg 0.49`): render SVG phức tạp
//!    có `<defs><linearGradient>` + `<clipPath>` chuẩn Figma/Illustrator.

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{
    Color, DamageReport, DamageTracker, LineCap, LineJoin, PaintCx, PathFillRule, Scene,
    StrokeStyle, SvgIcon, TextEngine, VectorPath,
};

const LUCIDE_CHECK_CIRCLE_SVG: &str = r##"
<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"
     fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="10"/>
  <path d="m9 12 2 2 4-4"/>
</svg>
"##;

fn star_path(cx: f32, cy: f32, r: f32) -> VectorPath {
    // Ngôi sao 5 cánh tự cắt (phân biệt rõ NonZero = đặc tâm vs EvenOdd = rỗng tâm!)
    let mut b = VectorPath::builder();
    let order = [0usize, 2, 4, 1, 3];
    for (step, &idx) in order.iter().enumerate() {
        let angle = -std::f32::consts::FRAC_PI_2 + idx as f32 * std::f32::consts::TAU / 5.0;
        let x = cx + angle.cos() * r;
        let y = cy + angle.sin() * r;
        if step == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.close();
    b.build()
}

fn build_vector_scene(icon_color: Color) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 320.0,
            height: 160.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);

    // 1. Ngôi sao NonZero (tâm tô kín màu vàng)
    cx.fill_path(
        star_path(65.0, 80.0, 45.0),
        PathFillRule::NonZero,
        Color::from_rgb8(250, 204, 21),
    );

    // 2. Ngôi sao EvenOdd (tâm rỗng hiện màu nền 15,23,42!)
    cx.fill_path(
        star_path(165.0, 80.0, 45.0),
        PathFillRule::EvenOdd,
        Color::from_rgb8(56, 189, 248),
    );

    // 3. Đường cong Cubic Bézier nét đứt (dashed stroke)
    let wave = VectorPath::from_svg_d("M 20 140 C 70 110, 120 155, 190 130").expect("parse wave");
    cx.stroke_path(
        wave,
        StrokeStyle::new(3.0)
            .with_cap(LineCap::Round)
            .with_join(LineJoin::Round)
            .with_dash(vec![8.0, 4.0], 0.0),
        Color::from_rgb8(168, 85, 247),
    );

    // 4. Icon Lucide SVG (`SvgIcon` 0-dep) ở góc phải
    let icon = SvgIcon::parse(LUCIDE_CHECK_CIRCLE_SVG).expect("parse lucide svg");
    cx.draw_svg(
        Rect {
            x: 235.0,
            y: 44.0,
            width: 64.0,
            height: 64.0,
        },
        icon,
        icon_color,
    );

    scene
}

#[test]
fn vector_path_parses_all_svg_d_commands_including_arcs() {
    let p = VectorPath::from_svg_d(
        "M 10 10 L 50 10 H 80 V 40 Q 90 60 60 70 T 20 80 A 15 15 0 0 1 10 60 Z",
    )
    .expect("parse full svg path d");
    assert!(!p.is_empty());
    let b = p.bounds().expect("bounds");
    assert!(b[2] >= 80.0 && b[3] >= 70.0);
    assert!(!p.flatten(0.5).is_empty());
}

#[cfg(feature = "software")]
#[test]
fn vector_path_nonzero_vs_evenodd_svg_and_partial_damage_pixel_exact_on_cpu() {
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();
    let mut sw_p = uicraft_runtime::SoftwareRenderer::new(320, 160).unwrap();
    let mut sw_f = uicraft_runtime::SoftwareRenderer::new(320, 160).unwrap();

    let s1 = build_vector_scene(Color::from_rgb8(34, 197, 94));
    let d1 = tracker.diff_and_commit(&s1, 320, 160, 1.0);
    sw_p.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let px = sw_p.pixmap().data();
    // Tâm ngôi sao NonZero (65, 80) phải là màu vàng (250, 204, 21)
    let nz_i = (80 * 320 + 65) * 4;
    assert_eq!((px[nz_i], px[nz_i + 1], px[nz_i + 2]), (250, 204, 21));

    // Tâm ngôi sao EvenOdd (165, 80) phải RỖNG (giữ đúng màu nền 15, 23, 42!)
    let eo_i = (80 * 320 + 165) * 4;
    assert_eq!((px[eo_i], px[eo_i + 1], px[eo_i + 2]), (15, 23, 42));

    // Đổi màu riêng icon SVG -> chỉ vùng icon bị dirty và khớp 100% bit-for-bit với Full Redraw!
    let s2 = build_vector_scene(Color::from_rgb8(244, 63, 94));
    let d2 = tracker.diff_and_commit(&s2, 320, 160, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)), "d2={d2:?}");

    sw_p.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    sw_f.render_scene(&s2, &mut text_f, 1.0);
    assert_eq!(
        sw_p.pixmap().data(),
        sw_f.pixmap().data(),
        "CPU Partial Damage với VectorPath + SvgIcon phải khớp 100% bit-for-bit!"
    );
}

#[cfg(feature = "gpu")]
#[test]
fn vector_path_svg_and_partial_damage_pixel_exact_on_gpu() {
    let Ok(mut gpu_p) = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 160) else {
        eprintln!("[skip] Không có adapter GPU khả dụng.");
        return;
    };
    let mut gpu_f = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 160).unwrap();
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    let s1 = build_vector_scene(Color::from_rgb8(34, 197, 94));
    let d1 = tracker.diff_and_commit(&s1, 320, 160, 1.0);
    gpu_p.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let px = gpu_p.readback_rgba();
    let nz_i = (80 * 320 + 65) * 4;
    assert_eq!((px[nz_i], px[nz_i + 1], px[nz_i + 2]), (250, 204, 21));
    let eo_i = (80 * 320 + 165) * 4;
    assert_eq!((px[eo_i], px[eo_i + 1], px[eo_i + 2]), (15, 23, 42));

    let s2 = build_vector_scene(Color::from_rgb8(244, 63, 94));
    let d2 = tracker.diff_and_commit(&s2, 320, 160, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)));

    gpu_p.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    gpu_f.render_scene(&s2, &mut text_f, 1.0);
    assert_eq!(
        gpu_p.readback_rgba(),
        gpu_f.readback_rgba(),
        "GPU Partial Damage với VectorPath + SvgIcon phải khớp 100% bit-for-bit!"
    );
}

#[cfg(feature = "svg-full")]
#[test]
fn svg_full_resvg_usvg_renders_gradients_and_clip_paths() {
    let complex_svg = r##"
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
      <defs>
        <linearGradient id="g" x1="0%" y1="0%" x2="100%" y2="0%">
          <stop offset="0%" stop-color="#ef4444"/>
          <stop offset="100%" stop-color="#3b82f6"/>
        </linearGradient>
        <clipPath id="c">
          <circle cx="50" cy="50" r="40"/>
        </clipPath>
      </defs>
      <rect x="0" y="0" width="100" height="100" fill="url(#g)" clip-path="url(#c)"/>
    </svg>
    "##;

    let doc = uicraft_runtime::SvgDocument::parse(complex_svg).expect("usvg parse");
    assert_eq!(doc.size().width, 100.0);
    let img = doc.rasterize(100, 100).expect("resvg rasterize");
    let px = img.rgba();

    // Góc ngoài clipPath (2, 2) phải trong suốt (alpha == 0)
    assert_eq!(px[(2 * 100 + 2) * 4 + 3], 0);
    // Cạnh trái trong vòng tròn (20, 50): thiên đỏ (R > B)
    let left_i = (50 * 100 + 20) * 4;
    assert!(px[left_i] > px[left_i + 2] && px[left_i + 3] == 255);
    // Cạnh phải trong vòng tròn (80, 50): thiên xanh dương (B > R)
    let right_i = (50 * 100 + 80) * 4;
    assert!(px[right_i + 2] > px[right_i] && px[right_i + 3] == 255);
}
