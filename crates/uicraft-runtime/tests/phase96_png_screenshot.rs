//! Phase 9.6: Kiểm thử 0-dep PNG Screenshot trên cả CPU (`SoftwareRenderer`) và GPU (`GpuOffscreenRenderer`).

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{Color, PaintCx, Scene, TextEngine};

fn build_demo_scene() -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 120.0,
            height: 80.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);
    cx.fill_rounded_rect(
        Rect {
            x: 16.0,
            y: 16.0,
            width: 88.0,
            height: 48.0,
        },
        10.0,
        Color::from_rgb8(56, 189, 248),
    );
    scene
}

fn assert_valid_png(png: &[u8], expected_w: u32, expected_h: u32) {
    assert!(png.len() > 64);
    assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(
        u32::from_be_bytes(png[16..20].try_into().unwrap()),
        expected_w
    );
    assert_eq!(
        u32::from_be_bytes(png[20..24].try_into().unwrap()),
        expected_h
    );
    assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
}

#[cfg(feature = "software")]
#[test]
fn software_renderer_encodes_valid_png_screenshot() {
    let scene = build_demo_scene();
    let mut te = TextEngine::with_empty_font_db();
    let mut sw = uicraft_runtime::SoftwareRenderer::new(120, 80).expect("software renderer");
    sw.render_scene(&scene, &mut te, 1.0);
    let png = sw.encode_png().expect("encode cpu png");
    assert_valid_png(&png, 120, 80);
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_offscreen_renderer_encodes_valid_png_screenshot() {
    let Ok(mut gpu) = uicraft_runtime::GpuOffscreenRenderer::try_new(120, 80) else {
        return;
    };
    let scene = build_demo_scene();
    let mut te = TextEngine::with_empty_font_db();
    gpu.render_scene(&scene, &mut te, 1.0);
    let png = gpu.encode_png().expect("encode gpu png");
    assert_valid_png(&png, 120, 80);
}
