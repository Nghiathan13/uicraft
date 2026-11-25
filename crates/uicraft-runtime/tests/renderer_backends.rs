//! Kiểm định hệ thống Display List (`Scene`), Text Shape Cache, SoftwareRenderer (clip + shadow),
//! và GPU Offscreen Backend (`wgpu 30` SDF Quads + Glyph Atlas).

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{Color, DrawCmd, PaintCx, Scene, TextEngine, TextStyle};

fn sample_scene() -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 400.0,
            height: 300.0,
        },
        &mut scene,
    );
    cx.clear(10, 20, 30);
    cx.draw_shadow(
        Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 80.0,
        },
        12.0,
        10.0,
        0.0,
        4.0,
        Color::from_rgba8(0, 0, 0, 140),
    );
    cx.fill_rounded_rect(
        Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 80.0,
        },
        12.0,
        Color::from_rgba8(37, 99, 235, 255),
    );
    cx.stroke_rounded_rect(
        Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 80.0,
        },
        12.0,
        2.0,
        Color::from_rgba8(147, 197, 253, 255),
    );
    cx.draw_text_centered(
        Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 80.0,
        },
        "Xin chào GPU!",
        TextStyle::new(16.0, (248, 250, 252)).bold(true),
    );

    // Clip rect chỉ cho phép vẽ trong (200..260, 20..80), nhưng vẽ khối đỏ rộng ra tận x=350!
    cx.push_clip(Rect {
        x: 200.0,
        y: 20.0,
        width: 60.0,
        height: 60.0,
    });
    cx.fill_rounded_rect(
        Rect {
            x: 200.0,
            y: 20.0,
            width: 150.0,
            height: 60.0,
        },
        0.0,
        Color::from_rgba8(239, 68, 68, 255),
    );
    cx.pop_clip();

    scene
}

#[test]
fn scene_records_display_list_and_text_engine_caches_shaped_layouts() {
    let scene = sample_scene();
    assert!(matches!(
        scene.commands()[0],
        DrawCmd::Clear {
            r: 10,
            g: 20,
            b: 30
        }
    ));
    assert!(scene.commands().len() >= 7);

    let mut text = TextEngine::new();
    let r = Rect {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 40.0,
    };
    let style = TextStyle::new(15.0, (255, 255, 255));

    let n1 = text
        .layout_glyphs(
            r,
            "Tiếng Việt có dấu",
            style,
            uicraft_runtime::TextAlign::Left,
            1.0,
        )
        .len();
    assert_eq!(text.cached_layouts(), 1);
    let n2 = text
        .layout_glyphs(
            r,
            "Tiếng Việt có dấu",
            style,
            uicraft_runtime::TextAlign::Left,
            1.0,
        )
        .len();
    assert_eq!(n1, n2);
    // Cache hit -> số mục trong cache vẫn đúng bằng 1!
    assert_eq!(text.cached_layouts(), 1);
}

#[cfg(feature = "software")]
#[test]
fn software_renderer_executes_scene_and_enforces_clip_rect() {
    let scene = sample_scene();
    let mut text = TextEngine::new();
    let mut sw = uicraft_runtime::SoftwareRenderer::new(400, 300).unwrap();
    sw.render_scene(&scene, &mut text, 1.0);

    let px = sw.pixmap();
    // Điểm (220, 40) nằm TRONG vùng clip -> có màu đỏ (239, 68, 68).
    let inside = px.pixel(220, 40).unwrap();
    assert_eq!((inside.red(), inside.green(), inside.blue()), (239, 68, 68));

    // Điểm (310, 40) nằm NGOÀI vùng clip (clip kết thúc ở x=260) -> giữ nguyên nền (10, 20, 30)!
    let outside = px.pixel(310, 40).unwrap();
    assert_eq!(
        (outside.red(), outside.green(), outside.blue()),
        (10, 20, 30)
    );
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_offscreen_renderer_executes_scene_when_adapter_available() {
    let scene = sample_scene();
    let mut text = TextEngine::new();
    match uicraft_runtime::GpuOffscreenRenderer::try_new(400, 300) {
        Ok(mut gpu) => {
            let quads = gpu.render_scene(&scene, &mut text, 1.0);
            // Phải có ít nhất shadow + fill + stroke + clipped rect (+ glyph quads).
            assert!(
                quads >= 4,
                "GPU ({}) phải sinh đủ quad, thực tế: {quads}",
                gpu.adapter_name()
            );
        }
        Err(reason) => {
            // Trên CI không có GPU thật: xác nhận lỗi trả về gọn gàng (không panic) để auto-fallback hoạt động!
            assert!(!reason.is_empty());
        }
    }
}
