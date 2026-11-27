//! Kiểm định Wave 9 — Phase 9.1:
//! 1. `BackdropBlur` (Glassmorphism) làm mờ thật nền checkerboard phía sau trên cả CPU & GPU RADV,
//!    hỗ trợ bo góc SDF + phủ màu `tint` + giữ nguyên độ nét nội dung vẽ chồng phía trên.
//! 2. 100% Exact Pixel Partial Damage khi vùng nền dưới kính mờ thay đổi (CPU & GPU).
//! 3. `StyleSheet` JSON & TOML parse token `backdrop_blur` + `backdrop_tint`.
//! 4. CSS Grid Ergonomics (`grid_layout`, `grid_columns`, `grid_item`, `grid_place`, `GridTrack`)
//!    trên `UnstyledTree` kèm Z-order hit-testing & `bounds_of`.

use uicraft_behaviors::{NodeId, Point, Rect, Size};
use uicraft_runtime::{
    BoxStyle, Color, DamageReport, DamageTracker, GridTrack, PaintCx, PartSpec, PartState, Scene,
    Style, StyleSheet, TextEngine, UnstyledTree, grid_columns, grid_item, grid_layout, grid_place,
};

fn build_glass_scene(badge_color: Color, blur_radius: f32) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 320.0,
            height: 200.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);

    // Nền checkerboard tương phản cao (trắng / xanh đậm) để kiểm chứng độ mờ!
    for row in 0..10 {
        for col in 0..16 {
            let color = if (row + col) % 2 == 0 {
                Color::from_rgb8(248, 250, 252)
            } else {
                Color::from_rgb8(30, 58, 138)
            };
            cx.fill_rounded_rect(
                Rect {
                    x: col as f64 * 20.0,
                    y: row as f64 * 20.0,
                    width: 20.0,
                    height: 20.0,
                },
                0.0,
                color,
            );
        }
    }

    // Thẻ Glassmorphism đặt đè ở giữa
    let glass_rect = Rect {
        x: 60.0,
        y: 40.0,
        width: 200.0,
        height: 120.0,
    };
    cx.backdrop_blur(
        glass_rect,
        16.0,
        blur_radius,
        Color::from_rgba8(15, 23, 42, 70),
    );
    cx.stroke_rounded_rect(glass_rect, 16.0, 1.5, Color::from_rgba8(255, 255, 255, 180));

    // Badge sắc nét vẽ đè LÊN TRÊN lớp kính mờ (phải giữ nguyên màu không bị mờ!)
    cx.fill_rounded_rect(
        Rect {
            x: 130.0,
            y: 85.0,
            width: 60.0,
            height: 30.0,
        },
        6.0,
        badge_color,
    );

    scene
}

fn channel_contrast(rgba: &[u8], width: u32, x0: u32, y0: u32, w: u32, h: u32) -> u8 {
    let mut min_r = 255u8;
    let mut max_r = 0u8;
    for y in y0..(y0 + h) {
        for x in x0..(x0 + w) {
            let r = rgba[((y * width + x) * 4) as usize];
            min_r = min_r.min(r);
            max_r = max_r.max(r);
        }
    }
    max_r.saturating_sub(min_r)
}

#[cfg(feature = "software")]
#[test]
fn backdrop_blur_softens_background_preserves_foreground_and_matches_partial_on_cpu() {
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();
    let mut sw_p = uicraft_runtime::SoftwareRenderer::new(320, 200).unwrap();
    let mut sw_f = uicraft_runtime::SoftwareRenderer::new(320, 200).unwrap();

    let s1 = build_glass_scene(Color::from_rgb8(239, 68, 68), 16.0);
    let d1 = tracker.diff_and_commit(&s1, 320, 200, 1.0);
    sw_p.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    // Kiểm chứng vùng nền checkerboard ngoài kính (x=0..40) có tương phản rất cao (>200),
    // còn vùng trong kính (x=76..116, y=56..96) đã bị làm mờ giảm tương phản mạnh!
    let px1 = sw_p.pixmap().data();
    let outside_contrast = channel_contrast(px1, 320, 0, 0, 40, 40) as u32;
    let blurred_contrast = channel_contrast(px1, 320, 76, 56, 40, 40) as u32;
    assert!(
        outside_contrast > 180,
        "Checkerboard ngoài kính phải sắc nét: {outside_contrast}"
    );
    assert!(
        blurred_contrast * 2 < outside_contrast,
        "Vùng trong BackdropBlur phải dịu tương phản rõ rệt: blur={blurred_contrast}, out={outside_contrast}"
    );

    // Badge sắc nét ở tâm (160, 100) phải giữ đúng màu đỏ (239, 68, 68)
    let center_i = (100 * 320 + 160) * 4;
    assert_eq!(px1[center_i], 239);
    assert_eq!(px1[center_i + 1], 68);
    assert_eq!(px1[center_i + 2], 68);

    // Đổi màu badge trên kính -> Partial Damage phải khớp 100.00% bit-for-bit với Full Redraw!
    let s2 = build_glass_scene(Color::from_rgb8(34, 197, 94), 16.0);
    let d2 = tracker.diff_and_commit(&s2, 320, 200, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)), "d2={d2:?}");

    sw_p.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    sw_f.render_scene(&s2, &mut text_f, 1.0);

    assert_eq!(
        sw_p.pixmap().data(),
        sw_f.pixmap().data(),
        "CPU Partial Damage với BackdropBlur phải khớp 100% bit-for-bit với Full Redraw!"
    );
}

#[cfg(feature = "gpu")]
#[test]
fn backdrop_blur_softens_background_and_matches_partial_on_gpu() {
    let Ok(mut gpu_p) = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 200) else {
        eprintln!("[skip] Không có adapter GPU khả dụng.");
        return;
    };
    let mut gpu_f = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 200).unwrap();
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    let s1 = build_glass_scene(Color::from_rgb8(239, 68, 68), 12.0);
    let d1 = tracker.diff_and_commit(&s1, 320, 200, 1.0);
    gpu_p.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let px1 = gpu_p.readback_rgba();
    let outside_contrast = channel_contrast(&px1, 320, 0, 0, 40, 40) as u32;
    let blurred_contrast = channel_contrast(&px1, 320, 76, 56, 40, 40) as u32;
    assert!(outside_contrast > 180);
    assert!(
        blurred_contrast * 4 < outside_contrast * 3,
        "GPU BackdropBlur phải làm mờ nền checkerboard rõ rệt: blur={blurred_contrast}, out={outside_contrast}"
    );

    // Đổi màu badge -> Partial Damage trên GPU phải khớp 100.00% với Full Redraw!
    let s2 = build_glass_scene(Color::from_rgb8(34, 197, 94), 12.0);
    let d2 = tracker.diff_and_commit(&s2, 320, 200, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)));

    gpu_p.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    gpu_f.render_scene(&s2, &mut text_f, 1.0);

    assert_eq!(
        gpu_p.readback_rgba(),
        gpu_f.readback_rgba(),
        "GPU Partial Damage với BackdropBlur phải khớp 100.00% bit-for-bit với Full Redraw!"
    );
}

#[test]
fn stylesheet_parses_backdrop_blur_and_css_grid_layouts_unstyled_tree() {
    let toml_src = r##"
[tokens]
glass_tint = "#0f172a80"

[parts.modal.base]
backdrop_blur = 14.0
backdrop_tint = "$glass_tint"
radius = 12.0
"##;
    let sheet = StyleSheet::from_toml(toml_src).expect("parse toml backdrop_blur");
    let resolved = sheet.style("modal").resolve(&PartState::new());
    let bb = resolved
        .backdrop_blur
        .expect("BoxStyle phải có backdrop_blur từ TOML");
    assert!((bb.blur_radius - 14.0).abs() < 1e-4);
    assert_eq!(bb.tint, Color::from_rgba8(15, 23, 42, 0x80));

    // Kiểm chứng CSS Grid 12-cột (`grid_columns`) + `grid_item` + `grid_layout` trên UnstyledTree
    let mut tree = UnstyledTree::new(NodeId(0), "Grid Dashboard");
    let mut root = grid_columns(12, 10.0);
    root.size = taffy::Size {
        width: taffy::Dimension::length(1200.0),
        height: taffy::Dimension::length(600.0),
    };
    tree.begin_frame(root, None);

    // Header chiếm đủ 12 cột x 1 hàng
    let mut header_l = grid_item(12, 1);
    header_l.size.height = taffy::Dimension::length(60.0);
    tree.add_part(
        None,
        PartSpec::new(NodeId(1))
            .layout(header_l)
            .interactive(true)
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgb8(30, 41, 59)))),
    );

    // Sidebar chiếm 3 cột, Main chiếm 9 cột trên hàng 2 (cao 400px)
    let mut sidebar_l = grid_place(1, 3, 2, 1);
    sidebar_l.size.height = taffy::Dimension::length(400.0);
    let mut main_l = grid_place(4, 9, 2, 1);
    main_l.size.height = taffy::Dimension::length(400.0);
    tree.add_part(
        None,
        PartSpec::new(NodeId(2)).layout(sidebar_l).interactive(true),
    );
    tree.add_part(
        None,
        PartSpec::new(NodeId(3)).layout(main_l).interactive(true),
    );

    tree.compute_layout(Size {
        width: 1200.0,
        height: 600.0,
    });

    let r_header = tree.bounds_of(NodeId(1)).unwrap();
    let r_sidebar = tree.bounds_of(NodeId(2)).unwrap();
    let r_main = tree.bounds_of(NodeId(3)).unwrap();

    assert!((r_header.width - 1200.0).abs() < 1.0);
    assert!((r_header.height - 60.0).abs() < 1.0);
    assert!(
        r_main.width > r_sidebar.width * 2.5,
        "Main (9 cols) phải rộng ~3x Sidebar (3 cols): main={}, sidebar={}",
        r_main.width,
        r_sidebar.width
    );
    assert!(r_main.x > r_sidebar.x + r_sidebar.width);
    assert_eq!(tree.hit_test(Point { x: 600.0, y: 30.0 }), Some(NodeId(1)));
    assert_eq!(tree.hit_test(Point { x: 100.0, y: 200.0 }), Some(NodeId(2)));
    assert_eq!(tree.hit_test(Point { x: 800.0, y: 200.0 }), Some(NodeId(3)));

    // Kiểm tra thêm `grid_layout` tùy chỉnh với `GridTrack::Px` + `GridTrack::MinMaxFr`
    let custom_grid = grid_layout(
        &[GridTrack::Px(240.0), GridTrack::MinMaxFr(300.0, 1.0)],
        &[GridTrack::Px(48.0), GridTrack::Fr(1.0)],
        12.0,
        8.0,
    );
    assert_eq!(custom_grid.display, taffy::Display::Grid);
    assert_eq!(custom_grid.grid_template_columns.len(), 2);
    assert_eq!(custom_grid.grid_template_rows.len(), 2);
}
