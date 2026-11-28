//! Kiểm chứng **100.00% Pixel-Exact Equivalence** giữa:
//! - Partial Damage Rendering (`DamageTracker` + `render_scene_damaged`)
//! - Full Redraw (`render_scene`)
//!
//! Chạy trên CẢ **CPU (`SoftwareRenderer`)** lẫn **GPU thật (`GpuOffscreenRenderer::readback_rgba`)**.
//! Bắt buộc khớp từng byte RGBA trên toàn bộ khung hình qua mọi tình huống: hover, di chuyển,
//! đóng/mở popup có bóng đổ, lớp bán trong suốt chồng nhau, và vùng cắt clip!

use std::borrow::Cow;

use uicraft_behaviors::{Rect, Size};
#[cfg(feature = "software")]
use uicraft_runtime::DamageRect;
use uicraft_runtime::{Color, DamageTracker, PaintCx, Scene, TextStyle};

const W: u32 = 480;
const H: u32 = 320;

fn build_complex_scene(
    hovered: Option<usize>,
    popup_open: bool,
    mover_x: f64,
    swap_z: bool,
) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: W as f64,
            height: H as f64,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);

    let style = TextStyle::new(13.0, (248, 250, 252)).bold(true);

    // 1. Lưới 12 nút bo góc + viền + chữ tiếng Việt
    for i in 0..12 {
        let col = i % 4;
        let row = i / 4;
        let rect = Rect {
            x: 16.0 + col as f64 * 112.0,
            y: 16.0 + row as f64 * 64.0,
            width: 100.0,
            height: 48.0,
        };
        let fill = if hovered == Some(i) {
            Color::from_rgba8(37, 99, 235, 255)
        } else {
            Color::from_rgba8(30, 41, 59, 255)
        };
        cx.fill_rounded_rect(rect, 8.0, fill);
        cx.stroke_rounded_rect(rect, 8.0, 1.5, Color::from_rgba8(71, 85, 105, 255));
        cx.draw_text_centered_cow(rect, Cow::Borrowed("Nút Việt"), style);
    }

    // 2. Vùng clip chứa khối di chuyển
    cx.push_clip(Rect {
        x: 20.0,
        y: 220.0,
        width: 220.0,
        height: 80.0,
    });
    cx.fill_rounded_rect(
        Rect {
            x: mover_x,
            y: 232.0,
            width: 90.0,
            height: 50.0,
        },
        6.0,
        Color::from_rgba8(16, 185, 129, 255),
    );
    cx.pop_clip();

    // 3. Hai khối bán trong suốt đè nhau kiểm tra Z-order swap
    let r1 = (
        Rect {
            x: 280.0,
            y: 220.0,
            width: 80.0,
            height: 60.0,
        },
        Color::from_rgba8(239, 68, 68, 180),
    );
    let r2 = (
        Rect {
            x: 310.0,
            y: 240.0,
            width: 80.0,
            height: 60.0,
        },
        Color::from_rgba8(234, 179, 8, 180),
    );
    if !swap_z {
        cx.fill_rounded_rect(r1.0, 6.0, r1.1);
        cx.fill_rounded_rect(r2.0, 6.0, r2.1);
    } else {
        cx.fill_rounded_rect(r2.0, 6.0, r2.1);
        cx.fill_rounded_rect(r1.0, 6.0, r1.1);
    }

    // 4. Popup nổi có bóng đổ nằm đè trực tiếp lên các nút ở hàng 1 & 2!
    if popup_open {
        let pop = Rect {
            x: 110.0,
            y: 50.0,
            width: 240.0,
            height: 110.0,
        };
        cx.draw_shadow(pop, 12.0, 12.0, 0.0, 6.0, Color::from_rgba8(0, 0, 0, 170));
        cx.fill_rounded_rect(pop, 12.0, Color::from_rgba8(17, 24, 39, 245));
        cx.stroke_rounded_rect(pop, 12.0, 2.0, Color::from_rgba8(56, 189, 248, 255));
        cx.draw_text_centered_cow(pop, Cow::Borrowed("Popup đè lớp"), style);
    }

    scene
}

fn test_frames() -> Vec<Scene> {
    vec![
        build_complex_scene(None, false, 30.0, false),
        build_complex_scene(Some(5), false, 30.0, false), // Hover 1 nút
        build_complex_scene(Some(5), false, 30.0, false), // Identical -> Damage::None
        build_complex_scene(Some(5), true, 30.0, false),  // Mở popup có bóng đổ đè lên nút
        build_complex_scene(Some(9), true, 180.0, false), // Di chuyển khối bị clip + đổi hover
        build_complex_scene(Some(9), false, 180.0, true), // Đóng popup (xóa sạch bóng!) + đảo Z-order
    ]
}

#[cfg(feature = "software")]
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
                first_diff = Some((x, y, a.to_vec(), b.to_vec()));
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
fn cpu_partial_damage_matches_full_redraw_100_percent_pixel_exact() {
    let frames = test_frames();
    let mut tracker = DamageTracker::new();
    let mut partial_sw = uicraft_runtime::SoftwareRenderer::new(W, H).unwrap();
    let mut full_sw = uicraft_runtime::SoftwareRenderer::new(W, H).unwrap();
    let mut text_partial = uicraft_runtime::TextEngine::new();
    let mut text_full = uicraft_runtime::TextEngine::new();

    for (idx, scene) in frames.iter().enumerate() {
        let report = tracker.diff_and_commit(scene, W, H, 1.0);
        let executed = partial_sw.render_scene_damaged(scene, &report, &mut text_partial, 1.0);
        full_sw.render_scene(scene, &mut text_full, 1.0);

        if idx == 1 {
            // Hover 1 nút chỉ được phép chạy rất ít lệnh thay vì cả 40+ lệnh!
            assert!(
                executed <= 5,
                "Hover 1 nút chỉ nên vẽ lại nút đó, thực tế chạy {executed} lệnh"
            );
        }
        if idx == 2 {
            assert_eq!(executed, 0, "Frame y hệt phải chạy đúng 0 lệnh!");
        }

        assert_rgba_exact(
            partial_sw.pixmap().data(),
            full_sw.pixmap().data(),
            W,
            &format!("CPU frame #{idx} ({report:?})"),
        );
    }
}

#[cfg(feature = "software")]
#[test]
fn cpu_scroll_blit_shifts_pixels_and_reports_exact_exposed_strip() {
    let mut sw = uicraft_runtime::SoftwareRenderer::new(200, 100).unwrap();
    let mut text = uicraft_runtime::TextEngine::new();
    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(
            Size {
                width: 200.0,
                height: 100.0,
            },
            &mut scene,
        );
        cx.clear(0, 0, 0);
        // Vẽ vạch xanh ngang ở y=40..50
        cx.fill_rounded_rect(
            Rect {
                x: 20.0,
                y: 40.0,
                width: 160.0,
                height: 10.0,
            },
            0.0,
            Color::from_rgb8(0, 200, 100),
        );
    }
    sw.render_scene(&scene, &mut text, 1.0);

    // Cuộn nội dung lên trên 15px trong vùng (10..190, 10..90)
    let region = DamageRect::new(10, 10, 180, 80);
    let exposed = sw
        .scroll_blit_vertical(region, -15)
        .expect("Phải trả dải mới lộ ở đáy");
    assert_eq!(exposed, DamageRect::new(10, 75, 180, 15));

    // Vạch xanh trước ở y=45 nay phải dịch chính xác lên y=30!
    let p = sw.pixmap().pixel(50, 30).unwrap();
    assert_eq!((p.red(), p.green(), p.blue()), (0, 200, 100));
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_partial_damage_matches_full_redraw_100_percent_pixel_exact() {
    let Ok(mut partial_gpu) = uicraft_runtime::GpuOffscreenRenderer::try_new(W, H) else {
        return; // Máy CI không có GPU adapter -> bỏ qua an toàn.
    };
    let mut full_gpu = uicraft_runtime::GpuOffscreenRenderer::try_new(W, H).unwrap();
    let mut tracker = DamageTracker::new();
    let mut text_partial = uicraft_runtime::TextEngine::new();
    let mut text_full = uicraft_runtime::TextEngine::new();

    for (idx, scene) in test_frames().iter().enumerate() {
        let report = tracker.diff_and_commit(scene, W, H, 1.0);
        let quads_partial =
            partial_gpu.render_scene_damaged(scene, &report, &mut text_partial, 1.0);
        let quads_full = full_gpu.render_scene(scene, &mut text_full, 1.0);

        if idx == 1 {
            assert!(
                quads_partial < quads_full / 4,
                "GPU Partial hover 1 nút phải gửi ít quad hơn rất nhiều ({quads_partial} vs {quads_full})"
            );
        }
        if idx == 2 {
            assert_eq!(quads_partial, 0, "Frame y hệt phải gửi đúng 0 GPU quad!");
        }

        let px_partial = partial_gpu.readback_rgba();
        let px_full = full_gpu.readback_rgba();
        assert_eq!(
            px_partial,
            px_full,
            "GPU Partial Damage ({}) lệch pixel so với Full Redraw ở frame #{idx} ({report:?})!",
            partial_gpu.adapter_name()
        );
    }
}
