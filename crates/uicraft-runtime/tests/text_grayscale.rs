#![cfg(feature = "software")]

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{PaintCx, Scene, SoftwareRenderer, TextEngine, TextStyle};

#[test]
fn grayscale_edges_keep_premultiplied_alpha_on_transparent_pixels() {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 100.0,
            height: 48.0,
        },
        &mut scene,
    );
    let rect = Rect {
        x: 8.25,
        y: 4.0,
        width: 72.0,
        height: 32.0,
    };
    let color = (232, 183, 124);
    cx.draw_text_left_cow(rect, "A", TextStyle::new(12.0, color).weight(300));
    let mut renderer = SoftwareRenderer::new(100, 48).unwrap();
    renderer.render_scene(&scene, &mut TextEngine::new(), 1.25);

    let mut transparent_edges = 0;
    for px in renderer.pixmap().data().as_chunks::<4>().0 {
        let alpha = u16::from(px[3]);
        transparent_edges += usize::from(alpha > 0 && alpha < 255);
        for (channel, foreground) in px[..3].iter().zip([color.0, color.1, color.2]) {
            assert_eq!(
                u16::from(*channel),
                (u16::from(foreground) * alpha + 127) / 255
            );
        }
    }
    assert!(
        transparent_edges > 0,
        "the glyph edges must keep fractional alpha"
    );
}

#[cfg(feature = "gpu")]
#[test]
fn grayscale_text_balances_light_and_dark_edges_on_both_backends() {
    use uicraft_runtime::{Color, GpuOffscreenRenderer};

    const PANEL: u32 = 320;
    const WIDTH: u32 = 2 * PANEL;
    const HEIGHT: u32 = 90;
    const DARK: u8 = 18;
    const LIGHT: u8 = 238;

    let mut gpu = match GpuOffscreenRenderer::try_new(WIDTH, HEIGHT) {
        Ok(gpu) => gpu,
        Err(reason) => {
            eprintln!("GPU grayscale test skipped: {reason}");
            return;
        }
    };
    let mut cpu = SoftwareRenderer::new(WIDTH, HEIGHT).unwrap();
    let mut text = TextEngine::new();
    let linear = |channel: u8| {
        let v = f64::from(channel) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let span = linear(LIGHT) - linear(DARK);
    for scale in [0.67, 1.0, 1.25, 1.5, 2.0, 4.0] {
        let size = Size {
            width: f64::from(WIDTH) / scale,
            height: f64::from(HEIGHT) / scale,
        };
        let mut scene = Scene::new();
        let mut cx = PaintCx::new_with_scale(size, &mut scene, scale);
        cx.clear(DARK, DARK, DARK);
        cx.fill_rounded_rect(
            Rect {
                x: size.width / 2.0,
                y: 0.0,
                width: size.width / 2.0,
                height: size.height,
            },
            0.0,
            Color::from_rgb8(LIGHT, LIGHT, LIGHT),
        );
        let rect = Rect {
            x: 10.25 / scale,
            y: 8.0 / scale,
            width: (f64::from(PANEL) - 20.0) / scale,
            height: 70.0 / scale,
        };
        cx.draw_text_left_cow(
            rect,
            "Tiếng Việt",
            TextStyle::new(12.0, (LIGHT, LIGHT, LIGHT)),
        );
        cx.draw_text_left_cow(
            Rect {
                x: rect.x + size.width / 2.0,
                ..rect
            },
            "Tiếng Việt",
            TextStyle::new(12.0, (DARK, DARK, DARK)),
        );
        cpu.render_scene(&scene, &mut text, scale);
        gpu.render_scene(&scene, &mut text, scale);
        let gpu = gpu.readback_rgba();
        let cpu = cpu.pixmap().data();

        let mut edge_count = 0;
        let mut gap = 0.0;
        for y in 1..HEIGHT - 1 {
            for x in 1..PANEL - 1 {
                let left = ((y * WIDTH + x) * 4) as usize;
                let right = left + PANEL as usize * 4;
                for index in [left, right] {
                    assert!(
                        cpu[index].abs_diff(gpu[index]) <= 1,
                        "scale={scale}, pixel={index}"
                    );
                }
                let light_ink = cpu[left];
                let dark_ink = cpu[right];
                if (DARK + 8..=LIGHT - 8).contains(&light_ink)
                    && (DARK + 8..=LIGHT - 8).contains(&dark_ink)
                {
                    edge_count += 1;
                    let light_strength = (linear(light_ink) - linear(DARK)) / span;
                    let dark_strength = (linear(LIGHT) - linear(dark_ink)) / span;
                    gap += (light_strength - dark_strength).abs();
                }
            }
        }
        assert!(edge_count > 0, "scale={scale}, no antialiased edges");
        let gap = gap / f64::from(edge_count);
        assert!(
            gap < 0.35,
            "scale={scale}, relative edge contrast difference {gap}"
        );
    }
}
