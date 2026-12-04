#![cfg(any(feature = "software", feature = "gpu"))]

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{Color, DamageReport, DamageTracker, PaintCx, Scene, TextEngine};

const ZOOMS: [f64; 16] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.2, 1.25, 1.33, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0,
];
const TILE_WIDTH: usize = 148;
const TILE_HEIGHT: usize = 124;
const WIDTH: usize = TILE_WIDTH * 4;
const HEIGHT: usize = TILE_HEIGHT * 3;
const WHITE: Color = Color::from_rgb8(255, 255, 255);

#[derive(Clone, Copy, Debug)]
enum Clip {
    None,
    Tight,
    CutLeft,
}

struct BorderCase {
    size: (f64, f64),
    radius: f32,
    stroke: f32,
    clip: Clip,
}

const CASES: [BorderCase; 12] = [
    BorderCase {
        size: (27.1, 20.7),
        radius: 0.0,
        stroke: 1.0,
        clip: Clip::None,
    },
    BorderCase {
        size: (29.0, 20.0),
        radius: 0.0,
        stroke: 0.4,
        clip: Clip::Tight,
    },
    BorderCase {
        size: (29.1, 20.3),
        radius: 0.0,
        stroke: 2.5,
        clip: Clip::CutLeft,
    },
    BorderCase {
        size: (27.1, 20.7),
        radius: 0.25,
        stroke: 1.0,
        clip: Clip::Tight,
    },
    BorderCase {
        size: (30.0, 24.0),
        radius: 1.0,
        stroke: 3.0,
        clip: Clip::None,
    },
    BorderCase {
        size: (29.3, 21.1),
        radius: 3.5,
        stroke: 2.0,
        clip: Clip::Tight,
    },
    BorderCase {
        size: (32.0, 22.0),
        radius: 8.0,
        stroke: 1.0,
        clip: Clip::None,
    },
    BorderCase {
        size: (34.0, 14.0),
        radius: 999.0,
        stroke: 1.5,
        clip: Clip::Tight,
    },
    BorderCase {
        size: (24.0, 23.5),
        radius: 999.0,
        stroke: 3.0,
        clip: Clip::None,
    },
    BorderCase {
        size: (12.0, 28.0),
        radius: 999.0,
        stroke: 7.0,
        clip: Clip::CutLeft,
    },
    BorderCase {
        size: (4.0, 3.0),
        radius: 3.0,
        stroke: 2.0,
        clip: Clip::None,
    },
    BorderCase {
        size: (31.0, 1.0),
        radius: 0.0,
        stroke: 1.0,
        clip: Clip::None,
    },
];

fn viewport(scale: f64) -> Size {
    Size {
        width: WIDTH as f64 / scale,
        height: HEIGHT as f64 / scale,
    }
}

fn case_rect(index: usize, case: &BorderCase, scale: f64) -> Rect {
    Rect {
        x: (index % 4 * TILE_WIDTH) as f64 / scale + 1.625,
        y: (index / 4 * TILE_HEIGHT) as f64 / scale + 1.375,
        width: case.size.0,
        height: case.size.1,
    }
}

fn matrix_scene(scale: f64) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(viewport(scale), &mut scene);
    cx.clear(0, 0, 0);
    for (index, case) in CASES.iter().enumerate() {
        let rect = case_rect(index, case, scale);
        match case.clip {
            Clip::None => {}
            Clip::Tight => cx.push_clip(rect),
            Clip::CutLeft => cx.push_clip(Rect {
                x: rect.x + 3.0 / scale,
                width: rect.width - 3.0 / scale,
                ..rect
            }),
        }
        cx.stroke_rounded_rect(rect, case.radius, case.stroke, WHITE);
        if !matches!(case.clip, Clip::None) {
            cx.pop_clip();
        }
    }
    scene
}

// Signed distance to a circular rounded rectangle. A whole pixel can be
// classified without depending on either backend's antialiasing kernel.
fn distance(x: f64, y: f64, half_w: f64, half_h: f64, radius: f64) -> f64 {
    let dx = x.abs() - (half_w - radius);
    let dy = y.abs() - (half_h - radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn assert_matrix(pixels: &[u8], scale: f64) {
    for (index, case) in CASES.iter().enumerate() {
        let rect = case_rect(index, case, scale);
        let x0 = (rect.x * scale).round();
        let y0 = (rect.y * scale).round();
        let x1 = ((rect.x + rect.width) * scale).round().max(x0 + 1.0);
        let y1 = ((rect.y + rect.height) * scale).round().max(y0 + 1.0);
        let half_w = (x1 - x0) * 0.5;
        let half_h = (y1 - y0) * 0.5;
        let stroke = (f64::from(case.stroke) * scale).floor().max(1.0);
        let radius = (f64::from(case.radius) * scale).min(half_w.min(half_h));
        let corner_extent = radius.max(stroke);
        let clip_left = match case.clip {
            Clip::CutLeft => x0 + 3.0,
            Clip::None | Clip::Tight => x0,
        };

        let tile_x = index % 4 * TILE_WIDTH;
        let tile_y = index / 4 * TILE_HEIGHT;
        let mut antialiased = 0;
        for y in tile_y..tile_y + TILE_HEIGHT {
            for x in tile_x..tile_x + TILE_WIDTH {
                let p = pixels[(y * WIDTH + x) * 4];
                let px = x as f64 + 0.5;
                let py = y as f64 + 0.5;
                let dx = px - (x0 + half_w);
                let dy = py - (y0 + half_h);
                let outer = distance(dx, dy, half_w, half_h, radius);
                let inner = if stroke < half_w.min(half_h) {
                    distance(
                        dx,
                        dy,
                        half_w - stroke,
                        half_h - stroke,
                        (radius - stroke).max(0.0),
                    )
                } else {
                    f64::INFINITY
                };
                let expected = if px < clip_left || px >= x1 || py < y0 || py >= y1 {
                    Some(0)
                } else if radius == 0.0
                    || dx.abs() + 0.5 <= half_w - corner_extent
                    || dy.abs() + 0.5 <= half_h - corner_extent
                {
                    // Test the straight runs where a whole pixel is clear of both corners.
                    Some(if outer < 0.0 && inner > 0.0 { 255 } else { 0 })
                } else if outer > 0.75 || inner < -0.75 {
                    Some(0)
                } else if outer < -0.75 && inner > 0.75 {
                    Some(255)
                } else {
                    None
                };
                if let Some(expected) = expected {
                    assert_eq!(p, expected, "zoom={scale}, border={index}, pixel=({x},{y})");
                }
                if p > 0 && p < 255 {
                    antialiased += 1;
                }
            }
        }
        if radius >= 3.0 {
            assert!(antialiased > 0, "zoom={scale}, rounded border={index}");
        }
    }
}

fn moving_border_scene(scale: f64, moved: bool) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(viewport(scale), &mut scene);
    cx.clear(18, 24, 32);
    let panel = Rect {
        x: 51.7,
        y: 13.2,
        width: 37.1,
        height: 30.0,
    };
    cx.stroke_rounded_rect(panel, 8.5, 2.5, WHITE);
    let rect = Rect {
        x: if moved { 54.1 } else { 26.2 },
        y: 15.35,
        width: 46.2,
        height: 17.3,
    };
    cx.push_rounded_clip(
        Rect {
            width: 20.2,
            ..rect
        },
        4.0,
    );
    cx.stroke_rounded_rect(rect, 5.0, 2.5, Color::from_rgba8(224, 34, 45, 160));
    cx.pop_clip();
    let circle = Rect {
        x: rect.x,
        y: 46.2,
        width: 14.0,
        height: 14.0,
    };
    cx.fill_rounded_rect(circle, 7.0, Color::from_rgba8(85, 120, 224, 160));
    cx.stroke_rounded_rect(circle, 7.0, 1.0, WHITE);
    scene
}

fn check_circle_matrix(mut render: impl FnMut(&Scene, f64) -> Vec<u8>) {
    const TILE: usize = 98;
    for scale in ZOOMS {
        let mut scene = Scene::new();
        let mut cx = PaintCx::new(viewport(scale), &mut scene);
        cx.clear(0, 0, 0);
        let mut cases = Vec::new();
        for (row, (phase_x, phase_y)) in
            [(0.2, 0.7), (0.5, 0.5), (0.7, 0.2)].into_iter().enumerate()
        {
            for (col, diameter) in [6.0, 14.0, 24.0].into_iter().enumerate() {
                for stroke in [false, true] {
                    let x = (col * 2 + usize::from(stroke)) * TILE;
                    let y = row * TILE;
                    let rect = Rect {
                        x: (x as f64 + phase_x) / scale,
                        y: (y as f64 + phase_y) / scale,
                        width: diameter,
                        height: diameter,
                    };
                    if stroke {
                        cx.stroke_rounded_rect(rect, (diameter * 0.5) as f32, 1.0, WHITE);
                    } else {
                        cx.fill_rounded_rect(rect, (diameter * 0.5) as f32, WHITE);
                    }
                    cases.push((x, y, phase_x, phase_y, diameter, stroke));
                }
            }
        }
        let pixels = render(&scene, scale);
        for (x, y, phase_x, phase_y, diameter, stroke) in cases {
            let radius = diameter * scale * 0.5;
            let inner_radius = radius - scale.floor().max(1.0);
            let coverage = |distance: f64, radius: f64| {
                let t = (0.5 + radius - distance).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            for dy in 0..TILE {
                for dx in 0..TILE {
                    let distance = (dx as f64 + 0.5 - phase_x - radius)
                        .hypot(dy as f64 + 0.5 - phase_y - radius);
                    let outer = coverage(distance, radius);
                    let hole = if stroke && inner_radius > 0.0 {
                        coverage(distance, inner_radius)
                    } else {
                        0.0
                    };
                    let actual = pixels[((y + dy) * WIDTH + x + dx) * 4];
                    let expected = ((outer - hole) * 255.0).round() as u8;
                    assert!(
                        actual.abs_diff(expected) <= 1,
                        "zoom={scale}, d={diameter}, stroke={stroke}, phase=({phase_x},{phase_y}), pixel=({dx},{dy}): {actual} vs {expected}"
                    );
                }
            }
        }
    }
}

fn damage_pair(scale: f64, text: &mut TextEngine) -> (Scene, Scene, DamageReport) {
    let initial = moving_border_scene(scale, false);
    let next = moving_border_scene(scale, true);
    let mut tracker = DamageTracker::new();
    tracker.diff_and_commit_preserving_resize(&initial, WIDTH as u32, HEIGHT as u32, scale, text);
    let damage =
        tracker.diff_and_commit_preserving_resize(&next, WIDTH as u32, HEIGHT as u32, scale, text);
    assert!(matches!(&damage, DamageReport::Partial(_)), "zoom={scale}");
    (initial, next, damage)
}

fn assert_same_pixels(partial: &[u8], full: &[u8], scale: f64) {
    let difference = partial
        .as_chunks::<4>()
        .0
        .iter()
        .zip(full.as_chunks::<4>().0.iter())
        .enumerate()
        .find(|(_, (left, right))| left != right);
    assert!(
        difference.is_none(),
        "zoom={scale}, first pixel mismatch: {difference:?}"
    );
}

#[cfg(feature = "software")]
#[test]
fn cpu_borders_are_pixel_aligned_at_each_zoom() {
    use uicraft_runtime::SoftwareRenderer;

    let mut renderer = SoftwareRenderer::new(WIDTH as u32, HEIGHT as u32).unwrap();
    let mut full = SoftwareRenderer::new(WIDTH as u32, HEIGHT as u32).unwrap();
    let mut text = TextEngine::new();
    for scale in ZOOMS {
        renderer.render_scene(&matrix_scene(scale), &mut text, scale);
        assert_matrix(renderer.pixmap().data(), scale);
        let (initial, next, damage) = damage_pair(scale, &mut text);
        renderer.render_scene(&initial, &mut text, scale);
        renderer.render_scene_damaged(&next, &damage, &mut text, scale);
        full.render_scene(&next, &mut text, scale);
        assert_same_pixels(renderer.pixmap().data(), full.pixmap().data(), scale);
    }
    check_circle_matrix(|scene, scale| {
        renderer.render_scene(scene, &mut text, scale);
        renderer.pixmap().data().to_vec()
    });
}

#[cfg(feature = "gpu")]
#[test]
fn gpu_borders_are_pixel_aligned_at_each_zoom() {
    use uicraft_runtime::GpuOffscreenRenderer;

    let renderer = || GpuOffscreenRenderer::try_new(WIDTH as u32, HEIGHT as u32);
    let mut renderer = match renderer() {
        Ok(renderer) => renderer,
        Err(reason) => {
            eprintln!("GPU test skipped: {reason}");
            return;
        }
    };
    eprintln!("Testing GPU borders on {}", renderer.adapter_name());
    let mut full = GpuOffscreenRenderer::try_new(WIDTH as u32, HEIGHT as u32).unwrap();
    let mut text = TextEngine::new();
    for scale in ZOOMS {
        renderer.render_scene(&matrix_scene(scale), &mut text, scale);
        assert_matrix(&renderer.readback_rgba(), scale);
        let (initial, next, damage) = damage_pair(scale, &mut text);
        renderer.render_scene(&initial, &mut text, scale);
        renderer.render_scene_damaged(&next, &damage, &mut text, scale);
        full.render_scene(&next, &mut text, scale);
        assert_same_pixels(&renderer.readback_rgba(), &full.readback_rgba(), scale);
    }
    check_circle_matrix(|scene, scale| {
        renderer.render_scene(scene, &mut text, scale);
        renderer.readback_rgba()
    });
}
