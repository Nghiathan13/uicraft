use uicraft_behaviors::{Point, Rect};
use uicraft_runtime::{ShapedLayout, TextAlign, TextEngine, TextOverflow, TextRun, TextStyle};

const ZOOMS: [f32; 16] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.2, 1.25, 1.33, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0,
];

#[test]
fn bounded_ellipsis_uses_full_lines_and_hides_a_marker_that_cannot_fit() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(12.0, (255, 255, 255))
        .line_height(16.0 / 12.0)
        .overflow(TextOverflow::Ellipsis);
    let label = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda";
    for scale in ZOOMS {
        let single_line = Rect {
            width: 48.0,
            height: 16.0,
            ..Rect::default()
        };
        let marker = engine
            .layout_single(single_line, "…", style, TextAlign::Left, scale)
            .glyphs[0]
            .cache_key
            .glyph_id;
        for count in [1, 2, 3, 4] {
            let rect = Rect {
                height: 16.0 * count as f64,
                ..single_line
            };
            let layout = engine.layout_single(rect, label, style, TextAlign::Left, scale);
            assert_eq!(
                layout.line_metrics(scale).len(),
                count,
                "zoom {scale}, {count} lines"
            );
            assert_eq!(
                layout.glyphs.last().unwrap().cache_key.glyph_id,
                marker,
                "zoom {scale}, {count} lines"
            );
        }
        let too_narrow = Rect {
            width: 2.0,
            ..single_line
        };
        assert!(
            engine
                .layout_single(too_narrow, label, style, TextAlign::Left, scale)
                .glyphs
                .is_empty(),
            "zoom {scale}"
        );
    }
}

fn assert_same_shape(actual: &ShapedLayout, expected: &ShapedLayout, scale: f32) {
    assert_eq!(
        actual.line_metrics(scale),
        expected.line_metrics(scale),
        "scale={scale}"
    );
    assert_eq!(actual.glyphs.len(), expected.glyphs.len(), "scale={scale}");
    for (a, b) in actual.glyphs.iter().zip(&expected.glyphs) {
        assert_eq!(
            (a.rel_x, a.rel_y, a.cache_key),
            (b.rel_x, b.rel_y, b.cache_key),
            "scale={scale}"
        );
    }
}

#[test]
fn kerning_and_selection_use_the_same_shaping_as_ellipsis_at_each_zoom() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(12.0, (255, 255, 255)).line_height(16.0 / 12.0);
    let rect = Rect {
        x: 10.25,
        y: 4.75,
        width: 160.0,
        height: 16.0,
    };
    for scale in ZOOMS {
        let separate = ["A", "V"]
            .into_iter()
            .map(|letter| engine.measure_text(letter, style, None, scale).width)
            .sum::<f32>();
        assert!(engine.measure_text("AV", style, None, scale).width < separate - 0.5);

        for sample in [
            "AV",
            "To",
            "office",
            "Tiếng Việt",
            "Tie\u{0302}\u{0301}ng Vie\u{0323}\u{0302}t",
        ] {
            let width = engine.measure_text(sample, style, None, scale).width;
            let clipped = engine
                .layout_single(rect, sample, style, TextAlign::Left, scale)
                .clone();
            let full_run = engine.layout_single(
                rect,
                sample,
                style.overflow(TextOverflow::Ellipsis),
                TextAlign::Left,
                scale,
            );
            assert_same_shape(&clipped, full_run, scale);
            assert!((clipped.text_metrics(scale).width - width).abs() < 1e-3);

            let start = engine.caret_rect_for_index(rect, sample, style, TextAlign::Left, 0, scale);
            let end = engine.caret_rect_for_index(
                rect,
                sample,
                style,
                TextAlign::Left,
                sample.len(),
                scale,
            );
            let selection = engine.selection_rects(
                rect,
                sample,
                style,
                TextAlign::Left,
                0..sample.len(),
                scale,
            );
            assert!(
                (end.x - start.x - f64::from(width)).abs() < 1e-3,
                "{sample:?} at {scale}"
            );
            assert_eq!(selection.len(), 1);
            assert!((selection[0].x - start.x).abs() < 1e-3);
            assert!((selection[0].x + selection[0].width - end.x).abs() < 1e-3);
        }
    }
}

#[test]
fn translation_does_not_change_measured_lines_wrap_or_ellipsis() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(12.0, (255, 255, 255))
        .weight(500)
        .line_height(16.0 / 12.0);
    let label = "System";
    let rich = [
        TextRun::new("Tiếng ", style),
        TextRun::new("Việt", style.weight(600)),
    ];

    let rect = Rect {
        width: 42.0,
        height: 48.0,
        ..Rect::default()
    };
    let expected = engine
        .layout_single(rect, label, style, TextAlign::Left, 1.25)
        .clone();
    let just_below = Rect {
        width: rect.width - 1e-8,
        ..rect
    };
    assert_same_shape(
        engine.layout_single(just_below, label, style, TextAlign::Left, 1.25),
        &expected,
        1.25,
    );

    for scale in ZOOMS {
        let native = f64::from(scale);
        let width = f64::from(engine.measure_text(label, style, None, scale).width);
        let rich_width = f64::from(
            engine
                .measure_rich_text(&rich, TextOverflow::Clip, None, scale)
                .width,
        );
        for align in [
            TextAlign::Left,
            TextAlign::Center,
            TextAlign::Right,
            TextAlign::Justify,
        ] {
            for width_shift in [-0.51, 0.17, 0.53, 1.0] {
                let rect = Rect {
                    x: 0.0,
                    y: 0.0,
                    width: width + width_shift / native,
                    height: 48.0,
                };
                let expected = engine
                    .layout_single(rect, label, style, align, scale)
                    .clone();
                let measured = engine.measure_text_aligned(
                    label,
                    style,
                    align,
                    Some(rect.width as f32),
                    scale,
                );
                assert_eq!(expected.line_metrics(scale).len(), measured.line_count);

                let ellipsis = style.overflow(TextOverflow::Ellipsis);
                let single_line = Rect {
                    height: 16.0,
                    ..rect
                };
                let expected_ellipsis = engine
                    .layout_single(single_line, label, ellipsis, align, scale)
                    .clone();
                let rich_rect = Rect {
                    width: rich_width + width_shift / native,
                    ..rect
                };
                let expected_rich = engine
                    .layout_rich(rich_rect, &rich, align, TextOverflow::Clip, scale)
                    .clone();

                for phase in [0.23, 0.51, 0.77] {
                    let x = (20.0 + phase) / native;
                    let y = (10.0 + phase) / native;
                    assert_same_shape(
                        engine.layout_single(Rect { x, y, ..rect }, label, style, align, scale),
                        &expected,
                        scale,
                    );
                    assert_same_shape(
                        engine.layout_single(
                            Rect {
                                x,
                                y,
                                ..single_line
                            },
                            label,
                            ellipsis,
                            align,
                            scale,
                        ),
                        &expected_ellipsis,
                        scale,
                    );
                    assert_same_shape(
                        engine.layout_rich(
                            Rect { x, y, ..rich_rect },
                            &rich,
                            align,
                            TextOverflow::Clip,
                            scale,
                        ),
                        &expected_rich,
                        scale,
                    );
                }
            }
        }
    }
}

#[test]
fn default_sans_rasterizes_each_weight_at_every_zoom() {
    let mut engine = TextEngine::new();
    let rect = Rect {
        width: 160.0,
        height: 24.0,
        ..Rect::default()
    };
    let weights = [100, 200, 300, 400, 450, 500, 550, 600, 650, 700, 800, 900];
    for italic in [false, true] {
        let style = TextStyle::new(12.0, (255, 255, 255)).italic(italic);
        let mut face = None;
        for scale in ZOOMS {
            for sample in ["System", "Tiếng Việt"] {
                let mut prev_ink = 0;
                for weight in weights {
                    let glyphs = engine
                        .layout_single(rect, sample, style.weight(weight), TextAlign::Left, scale)
                        .glyphs
                        .clone();
                    let mut ink = 0;
                    for glyph in glyphs {
                        let key = glyph.cache_key;
                        assert_ne!(key.glyph_id, 0, "missing glyph for {sample:?}");
                        assert_eq!(*face.get_or_insert(key.font_id), key.font_id);
                        if let Some(bitmap) = engine.rasterize_glyph(key) {
                            ink += bitmap.data.into_iter().map(u32::from).sum::<u32>();
                        }
                    }
                    assert!(
                        ink > prev_ink,
                        "{sample:?}, zoom={scale}, weight={weight}, italic={italic}: {ink} vs {prev_ink}"
                    );
                    prev_ink = ink;
                }
            }
        }
    }
}

#[test]
fn a_small_text_style_change_matches_a_fresh_shape() {
    let rect = Rect {
        width: 160.0,
        height: 24.0,
        ..Rect::default()
    };
    let base = TextStyle::new(12.0, (255, 255, 255)).line_height(1.33);
    let mut resized = base;
    resized.size = 12.03;
    let mut reused = TextEngine::new();
    let mut fresh = TextEngine::new();
    for scale in [1.0, 1.25, 1.5] {
        for changed in [
            resized,
            base.letter_spacing(0.0002),
            base.line_height(1.334),
        ] {
            let sample = "AV To office tiếng Việt";
            reused.layout_single(rect, sample, base, TextAlign::Left, scale);
            let layout = reused.layout_single(rect, sample, changed, TextAlign::Left, scale);
            let expected = fresh.layout_single(rect, sample, changed, TextAlign::Left, scale);
            assert_same_shape(layout, expected, scale);
        }
    }
}

#[test]
fn a_new_scale_matches_a_fresh_cache_even_below_one_percent_difference() {
    let rect = Rect {
        width: 100.0,
        height: 71.0,
        ..Rect::default()
    };
    let mut reused = TextEngine::new();
    let mut fresh = TextEngine::new();
    for (before, after) in [(0.8, 0.804), (1.25, 1.254), (1.33, 1.334), (2.5, 2.504)] {
        for (label, style) in [
            (
                "éW",
                TextStyle::new(52.0, (255, 255, 255)).overflow(TextOverflow::Ellipsis),
            ),
            ("System", TextStyle::new(12.0, (255, 255, 255))),
            ("Tiếng Việt 👋 مرحبا", TextStyle::new(15.0, (255, 255, 255))),
        ] {
            reused.layout_single(rect, label, style, TextAlign::Left, before);
            let actual = reused.layout_single(rect, label, style, TextAlign::Left, after);
            let expected = fresh.layout_single(rect, label, style, TextAlign::Left, after);
            assert_same_shape(actual, expected, after);
        }
    }
}

#[test]
fn caret_selection_and_hit_testing_follow_quarter_pixel_anchors() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(12.0, (255, 255, 255));
    let label = "AV Tiếng Việt";
    for scale in ZOOMS {
        let native = f64::from(scale);
        for align in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
            let rect = Rect {
                x: -5.0 / native,
                y: 8.0 / native,
                width: 360.0 / native,
                height: 96.0 / native,
            };
            let caret = |engine: &mut TextEngine, rect| {
                engine.caret_rect_for_index(rect, label, style, align, label.len(), scale)
            };
            let initial = caret(&mut engine, rect);
            for (shift, expected) in [
                (0.08, 0.0),
                (0.22, 0.25),
                (0.47, 0.5),
                (0.73, 0.75),
                (0.95, 1.0),
            ] {
                let moved = Rect {
                    x: rect.x + shift / native,
                    ..rect
                };
                let end = caret(&mut engine, moved);
                let selection =
                    engine.selection_rects(moved, label, style, align, 0..label.len(), scale);
                assert_eq!(selection.len(), 1);
                assert!(
                    ((end.x - initial.x) * native - expected).abs() < 1e-3,
                    "{align:?} at {scale}, shift={shift}"
                );
                assert!((selection[0].x + selection[0].width - end.x).abs() * native < 1e-3);
                let after_end = Point {
                    x: end.x + 0.01 / native,
                    y: end.y + end.height * 0.5,
                };
                assert_eq!(
                    engine.index_for_point(moved, label, style, align, after_end, scale),
                    label.len()
                );
            }
        }
    }
}

#[test]
fn a_fixed_right_edge_keeps_caret_and_selection_at_the_same_physical_origin() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(12.0, (255, 255, 255));
    let label = "Tiếng Việt";
    let align = TextAlign::Right;
    let rect = Rect {
        x: 8.38,
        y: 5.26,
        width: 100.0,
        height: 20.0,
    };

    for scale in ZOOMS {
        let native = f64::from(scale);
        let dx = 3.2 / native;
        let resized = Rect {
            x: rect.x + dx,
            width: rect.width - dx,
            ..rect
        };
        let caret = engine.caret_rect_for_index(rect, label, style, align, label.len(), scale);
        let next_caret =
            engine.caret_rect_for_index(resized, label, style, align, label.len(), scale);
        assert!(
            (caret.x - next_caret.x).abs() * native < 0.001,
            "scale={scale}"
        );
        let point = Point {
            x: next_caret.x,
            y: next_caret.y + 1.0 / native,
        };
        assert_eq!(
            engine.index_for_point(resized, label, style, align, point, scale),
            label.len()
        );
        let selection = engine.selection_rects(rect, label, style, align, 0..label.len(), scale);
        let next_selection =
            engine.selection_rects(resized, label, style, align, 0..label.len(), scale);
        assert_eq!(selection.len(), next_selection.len());
        for (a, b) in selection.iter().zip(next_selection) {
            assert!((a.x - b.x).abs() * native < 0.001, "scale={scale}");
        }
    }
}

#[cfg(any(feature = "software", feature = "gpu"))]
mod raster {
    use super::*;
    use uicraft_behaviors::Size;
    use uicraft_runtime::{Color, DamageReport, DamageTracker, PaintCx, Scene, SubpixelMode};

    const WIDTH: u32 = 400;
    const HEIGHT: u32 = 200;

    fn phase_scene(scale: f32, shift: f64, right_inset: f64) -> Scene {
        let native = f64::from(scale);
        let mut scene = Scene::new();
        let mut cx = PaintCx::new(
            Size {
                width: f64::from(WIDTH) / native,
                height: f64::from(HEIGHT) / native,
            },
            &mut scene,
        );
        cx.clear(0, 0, 0);
        let rect = Rect {
            x: (11.0 + shift) / native,
            y: 4.0 / native,
            width: 330.0 / native,
            height: 95.0 / native,
        };
        let style = TextStyle::new(16.0, (255, 255, 255));
        cx.draw_text_left_cow(rect, "AV Việt", style);
        cx.draw_rich_text(
            Rect {
                x: rect.x + right_inset / native,
                y: 100.0 / native,
                width: rect.width - right_inset / native,
                ..rect
            },
            vec![TextRun::new("AV Việt", style.subpixel(SubpixelMode::Rgb))],
            TextAlign::Right,
            TextOverflow::Clip,
        );
        scene
    }

    fn exercise_quarter_pixel_motion(
        mut render: impl FnMut(&Scene, &DamageReport, f64) -> Vec<u8>,
    ) {
        let mut engine = TextEngine::new();
        let row_border = WIDTH as usize * 4 * 100;
        for scale in ZOOMS {
            let native = f64::from(scale);
            let mut tracker = DamageTracker::new();
            let initial = phase_scene(scale, 0.02, 0.0);
            let report = tracker.diff_and_commit_preserving_resize(
                &initial,
                WIDTH,
                HEIGHT,
                native,
                &mut engine,
            );
            let mut before = render(&initial, &report, native);
            for (shift, unchanged) in [
                (0.09, true),
                (0.28, false),
                (0.53, false),
                (0.76, false),
                (0.96, false),
            ] {
                let next = phase_scene(scale, shift, 0.0);
                let report = tracker.diff_and_commit_preserving_resize(
                    &next,
                    WIDTH,
                    HEIGHT,
                    native,
                    &mut engine,
                );
                let partial = render(&next, &report, native);
                let full = render(&next, &DamageReport::Full, native);
                assert!(
                    partial == full,
                    "partial redraw differs at scale={scale}, shift={shift}"
                );
                if unchanged {
                    assert!(
                        report.is_none(),
                        "shift within the same phase at {scale}: {report:?}"
                    );
                    assert!(full == before);
                } else {
                    assert!(
                        matches!(report, DamageReport::Partial(_)),
                        "scale={scale}, {report:?}"
                    );
                    assert!(
                        full[..row_border] != before[..row_border],
                        "grayscale phase at {scale}, {shift}"
                    );
                    assert!(
                        full[row_border..] != before[row_border..],
                        "LCD phase at {scale}, {shift}"
                    );
                }
                before = full;
            }
            let resized = phase_scene(scale, 0.96, 3.6);
            let full = render(&resized, &DamageReport::Full, native);
            assert!(full == before, "fixed right edge moved glyphs at {scale}");
        }
    }

    fn scene(scale: f32, clip: Option<Rect>, radius: f32) -> Scene {
        let s = f64::from(scale);
        let mut scene = Scene::new();
        let viewport = Size {
            width: f64::from(WIDTH) / s,
            height: f64::from(HEIGHT) / s,
        };
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(0, 0, 0);
        if let Some(clip) = clip {
            if radius == 0.0 {
                cx.push_clip(clip);
            } else {
                cx.push_rounded_clip(clip, radius);
            }
        }
        let rect = Rect {
            x: 8.38,
            y: 8.26,
            width: viewport.width,
            height: 26.0,
        };
        let style = TextStyle::new(16.0, (255, 255, 255)).line_height(1.25);
        cx.draw_text_left_cow(rect, "Tiếng Việt", style);
        cx.draw_rich_text(
            Rect { y: 34.26, ..rect },
            vec![
                TextRun::new("ÅBC ", style.underline(true).subpixel(SubpixelMode::Rgb))
                    .with_bg(Color::from_rgb8(39, 70, 130)),
                TextRun::new("m 👋", style),
            ],
            TextAlign::Left,
            TextOverflow::Clip,
        );
        if clip.is_some() {
            cx.pop_clip();
        }
        scene
    }

    fn ink(pixels: &[u8], x: u32, y: u32) -> bool {
        let i = ((y * WIDTH + x) * 4) as usize;
        pixels[i..i + 3].iter().any(|&c| c != 0)
    }

    fn exercise_clip(mut render: impl FnMut(&Scene, &DamageReport, f64) -> Vec<u8>) {
        for scale in ZOOMS {
            let s = f64::from(scale);
            let full = DamageReport::Full;
            let initial = scene(scale, None, 0.0);
            let original = render(&initial, &full, s);
            let left = (0..WIDTH / 2)
                .find(|&x| (0..HEIGHT).any(|y| ink(&original, x, y)))
                .unwrap();
            let right = (left + 2..WIDTH / 2)
                .rev()
                .find(|&x| (0..HEIGHT).any(|y| ink(&original, x, y)))
                .unwrap();
            let top = (0..HEIGHT)
                .find(|&y| (0..WIDTH).any(|x| ink(&original, x, y)))
                .unwrap();
            let bottom = (0..HEIGHT)
                .rev()
                .find(|&y| (0..WIDTH).any(|x| ink(&original, x, y)))
                .unwrap();
            let clip = Rect {
                x: (f64::from(left) + 0.75) / s,
                y: (f64::from(top) + 0.75) / s,
                width: (f64::from(right - left) - 0.5) / s,
                height: (f64::from(bottom - top) - 0.5) / s,
            };
            let clipped_scene = scene(scale, Some(clip), 0.0);
            let clipped = render(&clipped_scene, &full, s);
            let mut kept = 0;
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    if x <= left || x >= right || y <= top || y >= bottom {
                        assert!(
                            !ink(&clipped, x, y),
                            "scale={scale}, escaped pixel=({x},{y})"
                        );
                    } else if ink(&clipped, x, y) {
                        kept += 1;
                    }
                }
            }
            assert!(kept > 0, "scale={scale}");

            let rounded = scene(scale, Some(clip), 12.0);
            let mut damage = DamageTracker::new();
            damage.diff_and_commit(&clipped_scene, WIDTH, HEIGHT, s);
            let update = damage.diff_and_commit(&rounded, WIDTH, HEIGHT, s);
            assert!(
                matches!(update, DamageReport::Partial(_)),
                "scale={scale}, {update:?}"
            );
            let partial = render(&rounded, &update, s);
            let full_rounded = render(&rounded, &full, s);
            assert!(
                clipped != full_rounded,
                "scale={scale}, rounded corners did not clip text"
            );
            assert!(
                partial == full_rounded,
                "scale={scale}, rounded text clip changed during partial redraw"
            );
        }
    }

    #[cfg(feature = "software")]
    #[test]
    fn cpu_text_respects_fractional_origins_and_clips() {
        let mut renderer = uicraft_runtime::SoftwareRenderer::new(WIDTH, HEIGHT).unwrap();
        let mut engine = TextEngine::new();
        let mut render = |scene: &Scene, damage: &DamageReport, scale| {
            renderer.render_scene_damaged(scene, damage, &mut engine, scale);
            renderer.pixmap().data().to_vec()
        };
        exercise_clip(&mut render);
        exercise_quarter_pixel_motion(&mut render);
    }

    #[cfg(feature = "gpu")]
    #[test]
    fn gpu_text_respects_fractional_origins_and_clips() {
        let mut renderer = match uicraft_runtime::GpuOffscreenRenderer::try_new(WIDTH, HEIGHT) {
            Ok(renderer) => renderer,
            Err(reason) => {
                eprintln!("GPU text zoom test skipped: {reason}");
                return;
            }
        };
        eprintln!("Text zoom GPU: {}", renderer.adapter_name());
        let mut engine = TextEngine::new();
        let mut render = |scene: &Scene, damage: &DamageReport, scale| {
            renderer.render_scene_damaged(scene, damage, &mut engine, scale);
            renderer.readback_rgba()
        };
        exercise_clip(&mut render);
        exercise_quarter_pixel_motion(&mut render);
    }
}
