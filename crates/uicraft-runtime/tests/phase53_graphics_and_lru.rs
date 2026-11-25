//! Kiểm chứng toàn diện Pha 5.3:
//! 1. Lazy `FontSystem` + Bounded LRU Eviction trên `TextEngine` (không vượt trần, giữ hot keys).
//! 2. `SemanticsNode::label` với `Cow<'static, str>` zero-alloc + `SemanticsTree::reset` tái sử dụng bộ nhớ.
//! 3. **100.00% Pixel-Exact Partial Damage** trên cả **CPU (`SoftwareRenderer`)** lẫn **GPU (`GpuOffscreenRenderer`)**
//!    cho **Linear Gradient**, **Radial Gradient**, và **Rounded Clip Mask** (`PushRoundedClip`)!

use std::borrow::Cow;

use uicraft_behaviors::{NodeId, Rect, Role, SemanticsNode, SemanticsTree, Size};
use uicraft_runtime::{Color, DamageTracker, PaintCx, Scene, TextAlign, TextEngine, TextStyle};

const W: u32 = 420;
const H: u32 = 280;

#[test]
fn text_engine_lazy_init_and_bounded_lru_evicts_cold_entries() {
    let mut engine = TextEngine::with_max_layouts(8);
    assert!(
        !engine.is_font_system_loaded(),
        "FontSystem phải lazy — chưa quét font khi chưa vẽ chữ!"
    );
    assert_eq!(engine.cached_layouts(), 0);
    assert_eq!(engine.max_layouts(), 8);

    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 160.0,
        height: 32.0,
    };
    let style = TextStyle::new(13.0, (255, 255, 255));

    // Chèn 8 nhãn đầu tiên (lấp đầy đúng trần 8).
    for i in 0..8 {
        let _ = engine.layout_glyphs(rect, &format!("Nhãn #{i}"), style, TextAlign::Left, 1.0);
    }
    assert!(engine.is_font_system_loaded());
    assert_eq!(engine.cached_layouts(), 8);
    assert_eq!(engine.evictions(), 0);

    // Làm "nóng" 2 nhãn #0 và #1 để chúng KHÔNG bị đẩy ra khi đầy trần.
    let _ = engine.layout_glyphs(rect, "Nhãn #0", style, TextAlign::Left, 1.0);
    let _ = engine.layout_glyphs(rect, "Nhãn #1", style, TextAlign::Left, 1.0);

    // Chèn thêm 20 nhãn mới -> LRU phải giữ kích thước <= 8 và liên tục evict mục lạnh!
    for i in 8..28 {
        let _ = engine.layout_glyphs(rect, &format!("Nhãn #{i}"), style, TextAlign::Left, 1.0);
        assert!(
            engine.cached_layouts() <= 8,
            "LRU không bao giờ được vượt trần max_layouts=8"
        );
    }
    assert!(
        engine.evictions() >= 20,
        "Phải evict ít nhất 20 mục lạnh, thực tế={}",
        engine.evictions()
    );
}

#[test]
fn semantics_node_cow_label_and_tree_reset_preserve_capacity() {
    let static_node = SemanticsNode::new(NodeId(1), Role::Button, "Lưu thay đổi");
    assert!(
        matches!(static_node.label, Cow::Borrowed("Lưu thay đổi")),
        "Nhãn tĩnh &'static str phải là Cow::Borrowed (0 heap alloc)!"
    );

    let mut tree = SemanticsTree::with_capacity(NodeId(0), 64);
    let cap_before = tree.nodes.capacity();
    assert!(cap_before >= 64);

    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(1)]));
    tree.push(static_node);
    assert_eq!(tree.nodes.len(), 2);

    // Reset giữ nguyên capacity đã cấp phát để tái sử dụng frame sau!
    tree.reset(NodeId(0), Some(NodeId(1)));
    assert!(tree.nodes.is_empty());
    assert_eq!(tree.focused, Some(NodeId(1)));
    assert_eq!(tree.nodes.capacity(), cap_before);
}

fn build_gradient_and_rounded_clip_scene(active: bool, badge_x: f64) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: W as f64,
            height: H as f64,
        },
        &mut scene,
    );
    cx.clear(12, 18, 32);

    // 1. Thẻ nền Linear Gradient đổi màu khi active
    let (g_start, g_end) = if active {
        (
            Color::from_rgb8(59, 130, 246),
            Color::from_rgb8(147, 51, 234),
        )
    } else {
        (Color::from_rgb8(30, 58, 138), Color::from_rgb8(88, 28, 135))
    };
    cx.fill_linear_gradient(
        Rect {
            x: 20.0,
            y: 20.0,
            width: 180.0,
            height: 90.0,
        },
        14.0,
        std::f32::consts::FRAC_PI_4,
        g_start,
        g_end,
    );

    // 2. Thẻ Radial Gradient tĩnh
    cx.fill_radial_gradient(
        Rect {
            x: 220.0,
            y: 20.0,
            width: 180.0,
            height: 90.0,
        },
        16.0,
        [0.35, 0.35],
        Color::from_rgb8(16, 185, 129),
        Color::from_rgb8(6, 78, 59),
    );

    // 3. Khung cắt bo góc lớn (PushRoundedClip) chứa huy hiệu di chuyển sát góc bo!
    let clip_rect = Rect {
        x: 24.0,
        y: 132.0,
        width: 372.0,
        height: 120.0,
    };
    cx.fill_rounded_rect(clip_rect, 24.0, Color::from_rgb8(30, 41, 59));
    cx.push_rounded_clip(clip_rect, 24.0);
    cx.fill_linear_gradient(
        Rect {
            x: badge_x,
            y: 120.0,
            width: 120.0,
            height: 80.0,
        },
        10.0,
        0.0,
        Color::from_rgb8(244, 63, 94),
        Color::from_rgb8(251, 146, 60),
    );
    cx.pop_clip();

    scene
}

fn assert_rgba_exact(partial: &[u8], full: &[u8], width: u32, ctx: &str) {
    assert_eq!(partial.len(), full.len());
    let mut diff_count = 0usize;
    let mut first_diff = None;
    for (idx, (a, b)) in partial
        .as_chunks::<4>()
        .0
        .iter()
        .zip(full.as_chunks::<4>().0)
        .enumerate()
    {
        if a != b {
            diff_count += 1;
            if first_diff.is_none() {
                let x = (idx as u32) % width;
                let y = (idx as u32) / width;
                first_diff = Some((x, y, *a, *b));
            }
        }
    }
    assert_eq!(
        diff_count, 0,
        "{ctx}: có {diff_count} pixel sai khác! Điểm đầu tiên: {first_diff:?}"
    );
}

#[cfg(feature = "software")]
#[test]
fn cpu_gradient_and_rounded_clip_partial_matches_full_100_percent_pixel_exact() {
    let frames = [
        build_gradient_and_rounded_clip_scene(false, 16.0),
        build_gradient_and_rounded_clip_scene(true, 16.0),
        build_gradient_and_rounded_clip_scene(true, 285.0), // Huy hiệu trượt sang góc bo bên phải!
        build_gradient_and_rounded_clip_scene(false, 140.0),
    ];

    let mut tracker = DamageTracker::new();
    let mut partial_sw = uicraft_runtime::SoftwareRenderer::new(W, H).unwrap();
    let mut full_sw = uicraft_runtime::SoftwareRenderer::new(W, H).unwrap();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    for (idx, scene) in frames.iter().enumerate() {
        let report = tracker.diff_and_commit(scene, W, H, 1.0);
        partial_sw.render_scene_damaged(scene, &report, &mut text_p, 1.0);
        full_sw.render_scene(scene, &mut text_f, 1.0);
        assert_rgba_exact(
            partial_sw.pixmap().data(),
            full_sw.pixmap().data(),
            W,
            &format!("CPU Gradient+RoundedClip frame #{idx} ({report:?})"),
        );
    }
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_gradient_and_rounded_clip_partial_matches_full_100_percent_pixel_exact() {
    let Ok(mut partial_gpu) = uicraft_runtime::GpuOffscreenRenderer::try_new(W, H) else {
        return;
    };
    let mut full_gpu = uicraft_runtime::GpuOffscreenRenderer::try_new(W, H).unwrap();
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    let frames = [
        build_gradient_and_rounded_clip_scene(false, 16.0),
        build_gradient_and_rounded_clip_scene(true, 16.0),
        build_gradient_and_rounded_clip_scene(true, 285.0),
        build_gradient_and_rounded_clip_scene(false, 140.0),
    ];

    for (idx, scene) in frames.iter().enumerate() {
        let report = tracker.diff_and_commit(scene, W, H, 1.0);
        partial_gpu.render_scene_damaged(scene, &report, &mut text_p, 1.0);
        full_gpu.render_scene(scene, &mut text_f, 1.0);
        let px_p = partial_gpu.readback_rgba();
        let px_f = full_gpu.readback_rgba();
        assert_rgba_exact(
            &px_p,
            &px_f,
            W,
            &format!("GPU Gradient+RoundedClip frame #{idx} ({report:?})"),
        );
    }
}
