//! Kiểm định toàn diện Wave 8 — Pha 8.1:
//! - Rich Typography (`FontFamily`, `weight`, `italic`, `underline`, `strikethrough`, `letter_spacing`,
//!   `line_height`, `TextAlign::Left|Center|Right|Justify`, `TextOverflow::Ellipsis`)
//! - Rich Text (`TextRun` trộn màu, font, nền highlight span & gạch chân/gạch ngang)
//! - Color Emoji RGBA8 thật (không ép đơn sắc)
//! - Subpixel LCD Anti-Aliasing (`Rgb` / `Bgr` 5-tap defringing + gamma)
//! - Exact Pixel Damage **100.00% bit-for-bit** trên cả **CPU (`SoftwareRenderer`)** lẫn **GPU (`GpuOffscreenRenderer`)**!

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{
    Color, DamageReport, DamageTracker, FontFamily, GlyphContent, PaintCx, Scene, StyleSheet,
    SubpixelMode, TextAlign, TextEngine, TextOverflow, TextRun, TextStyle,
};

fn build_rich_typography_scene(highlight_active: bool) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 560.0,
            height: 320.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);

    // Thẻ nền đứng im
    cx.fill_rounded_rect(
        Rect {
            x: 16.0,
            y: 16.0,
            width: 528.0,
            height: 288.0,
        },
        12.0,
        Color::from_rgb8(24, 34, 54),
    );

    // 1. Rich Text nhiều TextRun (màu, bold/italic, monospace inline code có nền, underline, strikethrough, Color Emoji)
    let badge_bg = if highlight_active {
        Color::from_rgba8(59, 130, 246, 110)
    } else {
        Color::from_rgba8(51, 65, 85, 160)
    };
    let runs = vec![
        TextRun::new(
            "Native Rust ",
            TextStyle::new(16.0, (248, 250, 252)).weight(700),
        ),
        TextRun::new(
            "RichText",
            TextStyle::new(16.0, (56, 189, 248))
                .family(FontFamily::Monospace)
                .underline(true),
        )
        .with_bg(badge_bg),
        TextRun::new(
            " · cũ ",
            TextStyle::new(15.0, (148, 163, 184))
                .italic(true)
                .strikethrough(true),
        ),
        TextRun::new(
            if highlight_active {
                "🚀 Active ✨"
            } else {
                "🎨 Idle"
            },
            TextStyle::new(16.0, (16, 185, 129)).weight(600),
        ),
    ];
    cx.draw_rich_text(
        Rect {
            x: 28.0,
            y: 28.0,
            width: 500.0,
            height: 44.0,
        },
        runs,
        TextAlign::Left,
        TextOverflow::Clip,
    );

    // 2. Ellipsis cắt chữ gọn trong khung hẹp
    cx.draw_text_aligned(
        Rect {
            x: 28.0,
            y: 84.0,
            width: 180.0,
            height: 28.0,
        },
        "Đoạn văn bản rất dài chắc chắn phải bị cắt dấu ba chấm cuối dòng",
        TextStyle::new(14.0, (226, 232, 240)).overflow(TextOverflow::Ellipsis),
        TextAlign::Left,
    );

    // 3. Căn phải (TextAlign::Right) + Serif Italic
    cx.draw_text_aligned(
        Rect {
            x: 240.0,
            y: 84.0,
            width: 288.0,
            height: 28.0,
        },
        "Căn phải · Serif Italic",
        TextStyle::new(14.0, (250, 204, 21))
            .family(FontFamily::Serif)
            .italic(true)
            .letter_spacing(0.05),
        TextAlign::Right,
    );

    // 4. Subpixel LCD RGB & BGR (cố tình đặt trong cùng scene để kiểm chứng cả Main + Subpixel pipeline + Partial Damage!)
    cx.draw_text_aligned(
        Rect {
            x: 28.0,
            y: 132.0,
            width: 500.0,
            height: 32.0,
        },
        if highlight_active {
            "Subpixel LCD RGB — 1x DPI Crisp Stems [ON]"
        } else {
            "Subpixel LCD RGB — 1x DPI Crisp Stems [OFF]"
        },
        TextStyle::new(15.0, (248, 250, 252))
            .family(FontFamily::SansSerif)
            .subpixel(SubpixelMode::Rgb),
        TextAlign::Left,
    );
    cx.draw_text_aligned(
        Rect {
            x: 28.0,
            y: 174.0,
            width: 500.0,
            height: 32.0,
        },
        "Subpixel LCD BGR — Mirrored Channel Order",
        TextStyle::new(15.0, (191, 219, 254))
            .family(FontFamily::Monospace)
            .subpixel(SubpixelMode::Bgr),
        TextAlign::Left,
    );

    // 5. Rounded clip bọc RichText (kiểm chứng rounded clip SDF tương thích cả Subpixel & RichText)
    cx.push_rounded_clip(
        Rect {
            x: 28.0,
            y: 220.0,
            width: 500.0,
            height: 60.0,
        },
        10.0,
    );
    cx.fill_rounded_rect(
        Rect {
            x: 28.0,
            y: 220.0,
            width: 500.0,
            height: 60.0,
        },
        10.0,
        Color::from_rgb8(30, 41, 59),
    );
    cx.draw_text_aligned(
        Rect {
            x: 40.0,
            y: 230.0,
            width: 476.0,
            height: 40.0,
        },
        "Đây là đoạn văn bản căn đều hai biên Justify trong khung cắt bo góc để kiểm chứng tính chính xác giữa CPU và GPU.",
        TextStyle::new(13.0, (203, 213, 225)).line_height(1.5),
        TextAlign::Justify,
    );
    cx.pop_clip();

    scene
}

#[test]
fn rich_typography_runs_decorations_align_and_ellipsis_shape_accurately() {
    let mut engine = TextEngine::new();
    let box_rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 320.0,
        height: 40.0,
    };

    // 1. TextAlign::Right dịch glyph sang phải hơn rõ rệt so với TextAlign::Left
    let left_x = engine
        .layout_single(
            box_rect,
            "Hello",
            TextStyle::new(14.0, (255, 255, 255)),
            TextAlign::Left,
            1.0,
        )
        .glyphs
        .first()
        .map(|g| g.rel_x)
        .expect("glyph");
    let right_x = engine
        .layout_single(
            box_rect,
            "Hello",
            TextStyle::new(14.0, (255, 255, 255)),
            TextAlign::Right,
            1.0,
        )
        .glyphs
        .first()
        .map(|g| g.rel_x)
        .expect("glyph");
    assert!(
        right_x > left_x + 150,
        "TextAlign::Right phải dịch chữ sang sát mép phải: left={left_x}, right={right_x}"
    );

    // 2. TextOverflow::Ellipsis cắt ngắn văn bản tràn khung hẹp
    let narrow = Rect {
        x: 0.0,
        y: 0.0,
        width: 90.0,
        height: 24.0,
    };
    let long = "Chuỗi văn bản rất dài vượt quá chiều rộng 90 pixel";
    let clipped_max_x = engine
        .layout_single(
            narrow,
            long,
            TextStyle::new(14.0, (255, 255, 255)).overflow(TextOverflow::Clip),
            TextAlign::Left,
            1.0,
        )
        .glyphs
        .len();
    let ellipsized = engine.layout_single(
        narrow,
        long,
        TextStyle::new(14.0, (255, 255, 255)).overflow(TextOverflow::Ellipsis),
        TextAlign::Left,
        1.0,
    );
    assert!(!ellipsized.glyphs.is_empty());
    assert!(
        ellipsized.glyphs.len() < clipped_max_x,
        "Ellipsis phải cắt bớt glyph tràn: ellipsized={} vs full={clipped_max_x}",
        ellipsized.glyphs.len()
    );

    // 3. Rich Text sinh đủ per-span color, background highlight, underline và strikethrough
    let runs = vec![
        TextRun::new(
            "Code",
            TextStyle::new(15.0, (56, 189, 248))
                .family(FontFamily::Monospace)
                .underline(true),
        )
        .with_bg(Color::from_rgba8(30, 58, 138, 180)),
        TextRun::new(
            " Strike",
            TextStyle::new(15.0, (248, 113, 113))
                .italic(true)
                .strikethrough(true),
        ),
    ];
    let shaped = engine.layout_rich(box_rect, &runs, TextAlign::Left, TextOverflow::Clip, 1.0);
    assert!(
        !shaped.backgrounds.is_empty(),
        "Span có .with_bg phải tạo DecorationRect nền"
    );
    assert!(
        shaped.decorations.len() >= 2,
        "Phải có ít nhất 2 thanh decoration (1 underline + 1 strikethrough), thực tế: {}",
        shaped.decorations.len()
    );
    assert!(
        shaped.glyphs.iter().any(|g| g.rgb == (56, 189, 248))
            && shaped.glyphs.iter().any(|g| g.rgb == (248, 113, 113)),
        "Mỗi TextRun phải giữ đúng màu riêng trên từng glyph"
    );
}

#[test]
fn stylesheet_parses_rich_typography_tokens_in_json_and_toml() {
    let toml_src = r##"
[tokens]
fg = "#f8fafc"

[parts.code_label.base]
text_color = "$fg"
font_size = 13.5
font_weight = 700
font_family = "monospace"
font_italic = true
text_underline = true
text_strikethrough = false
text_align = "right"
text_overflow = "ellipsis"
subpixel = "rgb"
"##;
    let sheet = StyleSheet::from_toml(toml_src).expect("parse toml");
    let resolved = sheet.style("code_label").resolve(&Default::default());
    assert_eq!(resolved.font_weight, Some(700));
    assert_eq!(resolved.font_family, Some(FontFamily::Monospace));
    assert_eq!(resolved.font_italic, Some(true));
    assert_eq!(resolved.text_underline, Some(true));
    assert_eq!(resolved.text_strikethrough, Some(false));
    assert_eq!(resolved.text_align, Some(TextAlign::Right));
    assert_eq!(resolved.text_overflow, Some(TextOverflow::Ellipsis));
    assert_eq!(resolved.subpixel, Some(SubpixelMode::Rgb));
}

#[test]
fn subpixel_lcd_produces_distinct_rgb_bgr_edge_coverage_and_preserves_solid_stems() {
    let mut engine = TextEngine::new();
    let glyphs = engine
        .layout_glyphs(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 40.0,
            },
            "H",
            TextStyle::new(24.0, (255, 255, 255)).subpixel(SubpixelMode::Rgb),
            TextAlign::Left,
            1.0,
        )
        .to_vec();
    let key = glyphs[0].cache_key;

    let rgb = engine
        .rasterize_glyph_with_mode(key, SubpixelMode::Rgb)
        .expect("rgb subpixel glyph");
    let bgr = engine
        .rasterize_glyph_with_mode(key, SubpixelMode::Bgr)
        .expect("bgr subpixel glyph");

    assert_eq!(rgb.content, GlyphContent::SubpixelRgb);
    assert_eq!(bgr.content, GlyphContent::SubpixelRgb);
    assert_eq!((rgb.width, rgb.height), (bgr.width, bgr.height));

    let mut has_subpixel_edge = false;
    let mut has_pure_white_stem = false;
    for (p_rgb, p_bgr) in rgb
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .zip(bgr.data.as_chunks::<4>().0.iter())
    {
        // BGR phải đảo đúng kênh R <-> B so với RGB, giữ nguyên G!
        assert_eq!(p_rgb[0], p_bgr[2]);
        assert_eq!(p_rgb[1], p_bgr[1]);
        assert_eq!(p_rgb[2], p_bgr[0]);
        if p_rgb[0] != p_rgb[2] {
            has_subpixel_edge = true;
        }
        if p_rgb[0] == 255 && p_rgb[1] == 255 && p_rgb[2] == 255 {
            has_pure_white_stem = true;
        }
    }
    assert!(
        has_subpixel_edge,
        "Subpixel LCD phải tạo độ phủ khác biệt theo từng kênh R/G/B ở cạnh nét dọc"
    );
    assert!(
        has_pure_white_stem,
        "Thân nét đặc phải đạt (255, 255, 255) tuyệt đối không bị ám màu"
    );
}

#[test]
fn damage_tracker_detects_rich_text_and_style_flag_changes() {
    let mut tracker = DamageTracker::new();
    let s1 = build_rich_typography_scene(false);
    let s2 = build_rich_typography_scene(true);

    assert!(tracker.diff_and_commit(&s1, 560, 320, 1.0).is_full());
    assert!(tracker.diff_and_commit(&s1, 560, 320, 1.0).is_none());

    let report = tracker.diff_and_commit(&s2, 560, 320, 1.0);
    assert!(
        matches!(report, DamageReport::Partial(ref rects) if !rects.is_empty()),
        "Đổi RichText + Subpixel text phải tạo Partial damage chính xác, thực tế: {report:?}"
    );
}

#[cfg(feature = "software")]
#[test]
fn rich_text_decorations_emoji_and_subpixel_partial_damage_pixel_exact_on_cpu() {
    let mut engine = TextEngine::new();
    let mut tracker = DamageTracker::new();
    let mut partial_renderer = uicraft_runtime::SoftwareRenderer::new(560, 320).expect("sw");
    let mut full_renderer = uicraft_runtime::SoftwareRenderer::new(560, 320).expect("sw");

    let s1 = build_rich_typography_scene(false);
    let s2 = build_rich_typography_scene(true);

    let d1 = tracker.diff_and_commit(&s1, 560, 320, 1.0);
    partial_renderer.render_scene_damaged(&s1, &d1, &mut engine, 1.0);

    let d2 = tracker.diff_and_commit(&s2, 560, 320, 1.0);
    assert!(d2.partial_rects().is_some());
    partial_renderer.render_scene_damaged(&s2, &d2, &mut engine, 1.0);

    full_renderer.render_scene(&s2, &mut engine, 1.0);

    assert_eq!(
        partial_renderer.pixmap().data(),
        full_renderer.pixmap().data(),
        "CPU Partial Damage với RichText + Ellipsis + Color Emoji + Subpixel LCD phải khớp 100.00% bit-for-bit!"
    );
}

#[cfg(feature = "gpu")]
#[test]
fn rich_text_decorations_emoji_and_subpixel_partial_damage_pixel_exact_on_gpu() {
    let Ok(mut partial_gpu) = uicraft_runtime::GpuOffscreenRenderer::try_new(560, 320) else {
        return;
    };
    let Ok(mut full_gpu) = uicraft_runtime::GpuOffscreenRenderer::try_new(560, 320) else {
        return;
    };

    let mut engine = TextEngine::new();
    let mut tracker = DamageTracker::new();
    let s1 = build_rich_typography_scene(false);
    let s2 = build_rich_typography_scene(true);

    let d1 = tracker.diff_and_commit(&s1, 560, 320, 1.0);
    let _ = partial_gpu.render_scene_damaged(&s1, &d1, &mut engine, 1.0);

    let d2 = tracker.diff_and_commit(&s2, 560, 320, 1.0);
    assert!(d2.partial_rects().is_some());
    let _ = partial_gpu.render_scene_damaged(&s2, &d2, &mut engine, 1.0);
    let partial_pixels = partial_gpu.readback_rgba();

    full_gpu.render_scene(&s2, &mut engine, 1.0);
    let full_pixels = full_gpu.readback_rgba();
    assert_eq!(
        partial_pixels, full_pixels,
        "GPU Partial Damage với RichText + Ellipsis + Color Emoji + Subpixel LCD phải khớp 100.00% bit-for-bit!"
    );
}
