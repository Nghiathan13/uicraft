//! Kiểm định toàn diện Wave 8 — Pha 8.2:
//! - `TextEngine::measure_text` & `measure_rich_text` (kích thước nội tại logical px cho Taffy, HiDPI scale, wrap)
//! - `TextEngine::line_metrics` & `rich_line_metrics` (dòng logic, soft-wrap, byte_range, top/baseline/height/width)
//! - `TextEngine::index_for_point` (hit-testing chính xác từng cụm UTF-8 tiếng Việt, emoji, đa dòng, BiDi LTR+RTL)
//! - `TextEngine::caret_rect_for_index` (con trỏ đúng dòng, đúng biên UTF-8, dòng trống, không bao giờ panic)
//! - `TextEngine::selection_rects` (bôi đen đa dòng, dòng trống, soft-wrap, BiDi)
//! - **Per-Line Shaped Layout Cache (`LineLayoutCache`)**: chứng minh sửa 1 dòng trong tài liệu 100 dòng
//!   hit **99/100 dòng** (chỉ gọi HarfBuzz shape đúng 1 dòng thay đổi) + Bounded LRU Eviction!

use uicraft_behaviors::{Point, Rect};
use uicraft_runtime::{Color, FontFamily, TextAlign, TextEngine, TextOverflow, TextRun, TextStyle};

#[test]
fn measure_text_intrinsic_size_wrapping_hidpi_and_layout_to_paint_cache_reuse() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(14.0, (255, 255, 255));
    let sample = "Native Rust UI TextEngine với Per-Line Layout Cache chuẩn GPUI";

    // 1. Đo không giới hạn chiều rộng -> luôn nằm trên đúng 1 dòng
    let unwrapped = engine.measure_text(sample, style, None, 1.0);
    assert_eq!(unwrapped.line_count, 1);
    assert!(unwrapped.width > 200.0);
    assert!(unwrapped.height >= 16.0);

    // 2. Đo có giới hạn chiều rộng hẹp -> tự soft-wrap thành nhiều dòng
    let wrapped = engine.measure_text(sample, style, Some(150.0), 1.0);
    assert!(
        wrapped.line_count >= 2,
        "Chuỗi dài trong khung 150px phải xuống dòng: {wrapped:?}"
    );
    assert!(wrapped.width <= 155.0);
    assert!(wrapped.height > unwrapped.height);

    // 3. HiDPI scale = 2.0 vẫn trả về kích thước logical nhất quán với scale = 1.0
    let unwrapped_2x = engine.measure_text(sample, style, None, 2.0);
    assert!(
        (unwrapped_2x.width - unwrapped.width).abs() < 8.0,
        "Logical width ở 2x ({}) phải gần khớp 1x ({})",
        unwrapped_2x.width,
        unwrapped.width
    );
    assert!(
        (unwrapped_2x.height - unwrapped.height).abs() < 2.0,
        "Logical height ở 2x ({}) phải gần khớp 1x ({})",
        unwrapped_2x.height,
        unwrapped.height
    );

    // 4. Tái sử dụng 100% Per-Line Cache giữa bước đo layout (`measure_text`) và bước vẽ (`layout_single`)!
    let misses_before = engine.line_cache_misses();
    let hits_before = engine.line_cache_hits();
    let _ = engine.layout_single(
        Rect {
            x: 10.0,
            y: 20.0,
            width: 150.0,
            height: 200.0,
        },
        sample,
        style,
        TextAlign::Left,
        1.0,
    );
    assert_eq!(
        engine.line_cache_misses(),
        misses_before,
        "layout_single ở cùng bề rộng sau measure_text không được shape lại HarfBuzz!"
    );
    assert!(
        engine.line_cache_hits() > hits_before,
        "Phải tăng số lần trúng Per-Line Cache"
    );
}

#[test]
fn hit_test_and_caret_rect_roundtrip_vietnamese_utf8_emoji_and_empty_lines() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(15.0, (248, 250, 252));
    let rect = Rect {
        x: 24.0,
        y: 30.0,
        width: 420.0,
        height: 200.0,
    };
    let text = "Xin chào Rust\nDòng thứ hai\n";

    let lines = engine.line_metrics(rect, text, style, TextAlign::Left, 1.0);
    assert_eq!(
        lines.len(),
        3,
        "Phải có đúng 3 dòng (gồm cả dòng trống sau '\\n' cuối): {lines:?}"
    );
    assert_eq!(lines[0].logical_line, 0);
    assert_eq!(lines[1].logical_line, 1);
    assert_eq!(lines[2].logical_line, 2);
    assert!(!lines[0].is_wrapped && !lines[1].is_wrapped && !lines[2].is_wrapped);
    assert!(lines[1].top > lines[0].top);
    assert!(lines[2].top > lines[1].top);
    assert_eq!(lines[2].byte_range, text.len()..text.len());

    // Kiểm tra caret tăng đơn điệu theo từng ký tự UTF-8 trên dòng 0 ("Xin chào Rust")
    let line0_end = text.find('\n').unwrap();
    let mut prev_x = rect.x - 1.0;
    for (byte_idx, _) in text[..line0_end].char_indices() {
        let caret = engine.caret_rect_for_index(rect, text, style, TextAlign::Left, byte_idx, 1.0);
        assert!(
            caret.x >= prev_x,
            "Caret phải dịch sang phải theo byte_idx={byte_idx}: prev={prev_x}, cur={}",
            caret.x
        );
        assert!((caret.y - (rect.y + lines[0].top as f64)).abs() < 1.0);
        prev_x = caret.x;
    }

    // Bấm ngay bên trái khung -> về đầu dòng 0 (byte 0)
    let hit_start = engine.index_for_point(
        rect,
        text,
        style,
        TextAlign::Left,
        Point {
            x: rect.x - 10.0,
            y: rect.y + lines[0].top as f64 + 6.0,
        },
        1.0,
    );
    assert_eq!(hit_start, 0);

    // Bấm xa bên phải dòng 0 -> cuối dòng 0 (`line0_end`)
    let hit_end0 = engine.index_for_point(
        rect,
        text,
        style,
        TextAlign::Left,
        Point {
            x: rect.x + 390.0,
            y: rect.y + lines[0].top as f64 + 6.0,
        },
        1.0,
    );
    assert_eq!(hit_end0, line0_end);

    // Bấm vào dòng 1 -> rơi đúng trong dải byte của dòng 1 và luôn nằm trên biên UTF-8 hợp lệ
    let caret_mid1 = engine.caret_rect_for_index(
        rect,
        text,
        style,
        TextAlign::Left,
        line0_end + 1 + "Dòng ".len(),
        1.0,
    );
    let hit_mid1 = engine.index_for_point(
        rect,
        text,
        style,
        TextAlign::Left,
        Point {
            x: caret_mid1.x + 0.2,
            y: caret_mid1.y + caret_mid1.height * 0.5,
        },
        1.0,
    );
    assert!(text.is_char_boundary(hit_mid1));
    assert!(
        hit_mid1 >= lines[1].byte_range.start && hit_mid1 <= lines[1].byte_range.end,
        "Click trên dòng 1 phải rơi vào dải dòng 1: hit={hit_mid1}, range={:?}",
        lines[1].byte_range
    );

    // Bấm vào dòng trống cuối (dòng 2) -> trả về đúng `text.len()`
    let hit_empty = engine.index_for_point(
        rect,
        text,
        style,
        TextAlign::Left,
        Point {
            x: rect.x + 50.0,
            y: rect.y + lines[2].top as f64 + 6.0,
        },
        1.0,
    );
    assert_eq!(hit_empty, text.len());

    // Caret tại dòng trống cuối nằm đúng đỉnh dòng 2
    let caret_empty =
        engine.caret_rect_for_index(rect, text, style, TextAlign::Left, text.len(), 1.0);
    assert!((caret_empty.y - (rect.y + lines[2].top as f64)).abs() < 1.0);

    // Bảo vệ an toàn: truyền byte index giữa ký tự UTF-8 ('à' = 2 bytes) hoặc vượt len KHÔNG BAO GIỜ panic
    let mid_utf8 = text.find('à').unwrap() + 1;
    assert!(!text.is_char_boundary(mid_utf8));
    let safe_caret = engine.caret_rect_for_index(rect, text, style, TextAlign::Left, mid_utf8, 1.0);
    assert!(safe_caret.height > 0.0);
    let oob_caret = engine.caret_rect_for_index(rect, text, style, TextAlign::Left, 99_999, 1.0);
    assert!((oob_caret.y - caret_empty.y).abs() < 1.0);
}

#[test]
fn selection_rects_cover_multiline_empty_lines_and_soft_wrapped_paragraphs() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(14.0, (255, 255, 255));
    let rect = Rect {
        x: 10.0,
        y: 12.0,
        width: 360.0,
        height: 200.0,
    };

    // 1. Chọn xuyên qua dòng trống ("Line Alpha\n\nLine Gamma")
    let text = "Line Alpha\n\nLine Gamma";
    let sel = engine.selection_rects(rect, text, style, TextAlign::Left, 2..(text.len() - 2), 1.0);
    assert_eq!(
        sel.len(),
        3,
        "Bôi đen xuyên 3 dòng (có dòng trống ở giữa) phải sinh đúng 3 hình chữ nhật: {sel:?}"
    );
    assert!(sel[0].width > 10.0);
    assert!(sel[1].width >= 4.0); // dấu báo dòng trống đang được chọn
    assert!(sel[2].width > 10.0);
    assert!(sel[1].y > sel[0].y && sel[2].y > sel[1].y);

    // 2. Soft-wrap trong khung hẹp -> đánh dấu `is_wrapped == true` và sinh selection rect cho từng dòng wrap
    let narrow = Rect {
        x: 0.0,
        y: 0.0,
        width: 110.0,
        height: 200.0,
    };
    let para = "Alpha Beta Gamma Delta Epsilon Zeta Eta Theta";
    let w_lines = engine.line_metrics(narrow, para, style, TextAlign::Left, 1.0);
    assert!(w_lines.len() >= 2);
    assert!(!w_lines[0].is_wrapped);
    assert!(w_lines[1].is_wrapped);
    assert_eq!(w_lines[0].logical_line, 0);
    assert_eq!(w_lines[1].logical_line, 0);

    let w_sel = engine.selection_rects(narrow, para, style, TextAlign::Left, 0..para.len(), 1.0);
    assert_eq!(w_sel.len(), w_lines.len());
}

#[test]
fn bidi_mixed_ltr_and_rtl_hit_test_caret_and_selection_work_safely() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(16.0, (255, 255, 255));
    let rect = Rect {
        x: 20.0,
        y: 20.0,
        width: 400.0,
        height: 60.0,
    };
    // Chuỗi BiDi trộn Latin (LTR) + Hebrew (RTL) + Latin (LTR)
    let bidi = "abc שלום def";
    let rtl_start = bidi.find('ש').unwrap();
    let rtl_end = bidi.find(" def").unwrap();

    // Caret tại đầu và cuối đoạn đều hợp lệ, nằm trong khung
    let c_start = engine.caret_rect_for_index(rect, bidi, style, TextAlign::Left, 0, 1.0);
    let c_rtl_start =
        engine.caret_rect_for_index(rect, bidi, style, TextAlign::Left, rtl_start, 1.0);
    let c_rtl_end = engine.caret_rect_for_index(rect, bidi, style, TextAlign::Left, rtl_end, 1.0);
    let c_end = engine.caret_rect_for_index(rect, bidi, style, TextAlign::Left, bidi.len(), 1.0);

    assert!(c_end.x > c_start.x);
    assert!(c_rtl_start.x >= rect.x && c_rtl_end.x >= rect.x);

    // Hit-test mọi điểm quét ngang trên dòng đều trả về biên UTF-8 hợp lệ
    for step in 0..20 {
        let px = rect.x + step as f64 * 12.0;
        let idx = engine.index_for_point(
            rect,
            bidi,
            style,
            TextAlign::Left,
            Point {
                x: px,
                y: rect.y + 10.0,
            },
            1.0,
        );
        assert!(bidi.is_char_boundary(idx));
        assert!(idx <= bidi.len());
    }

    // Selection cắt ngang từ phần LTR vào phần RTL sinh rect hợp lệ không rỗng
    let sel = engine.selection_rects(
        rect,
        bidi,
        style,
        TextAlign::Left,
        1..(rtl_start + 'ש'.len_utf8() + 'ל'.len_utf8()),
        1.0,
    );
    assert!(!sel.is_empty());
    assert!(sel.iter().all(|r| r.width > 0.0 && r.height > 0.0));
}

#[test]
fn per_line_layout_cache_reuses_99_of_100_lines_on_single_line_edit_and_evicts_lru() {
    let mut engine = TextEngine::new();
    let style = TextStyle::new(13.0, (226, 232, 240)).family(FontFamily::Monospace);
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 600.0,
        height: 2400.0,
    };

    let mut lines_vec: Vec<String> = (0..100)
        .map(|i| format!("let line_{i:03} = \"Nội dung dòng số {i:03}\";"))
        .collect();
    let doc_v1 = lines_vec.join("\n");

    // Lần 1: định hình 100 dòng mới -> 100 misses, 0 hits
    let m1 = engine.line_metrics(rect, &doc_v1, style, TextAlign::Left, 1.0);
    assert_eq!(m1.len(), 100);
    assert_eq!(engine.line_cache_misses(), 100);
    assert_eq!(engine.line_cache_hits(), 0);
    assert_eq!(engine.cached_lines(), 100);

    // Chỉnh sửa DUY NHẤT dòng 42 -> định hình lại toàn bộ 100 dòng
    lines_vec[42] = "let line_042 = \"Đã chỉnh sửa dòng 42!\";".to_string();
    let doc_v2 = lines_vec.join("\n");

    let hits_before = engine.line_cache_hits();
    let misses_before = engine.line_cache_misses();
    let m2 = engine.line_metrics(rect, &doc_v2, style, TextAlign::Left, 1.0);
    assert_eq!(m2.len(), 100);

    let delta_hits = engine.line_cache_hits() - hits_before;
    let delta_misses = engine.line_cache_misses() - misses_before;
    assert_eq!(
        delta_hits, 99,
        "99/100 dòng không đổi phải hit 100% Per-Line Cache!"
    );
    assert_eq!(
        delta_misses, 1,
        "Chỉ đúng 1 dòng thay đổi (#42) được shape lại bằng HarfBuzz!"
    );

    // Kiểm chứng Bounded LRU Eviction trên Per-Line Cache giữ Peak RAM phẳng
    let mut bounded = TextEngine::with_cache_limits(64, 32);
    assert_eq!(bounded.max_lines(), 32);
    let many_lines: String = (0..60)
        .map(|i| format!("Dòng độc nhất #{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let _ = bounded.measure_text(&many_lines, style, Some(400.0), 1.0);
    assert!(
        bounded.cached_lines() <= 32,
        "Per-Line Cache không được vượt trần max_lines=32, thực tế={}",
        bounded.cached_lines()
    );
    assert!(
        bounded.line_evictions() > 0,
        "Phải ghi nhận eviction khi vượt trần Per-Line Cache"
    );
}

#[test]
fn rich_text_metrics_hit_testing_and_per_line_cache_reuse() {
    let mut engine = TextEngine::new();
    let rect = Rect {
        x: 16.0,
        y: 16.0,
        width: 480.0,
        height: 160.0,
    };

    let make_runs = |line1_suffix: &'static str| {
        vec![
            TextRun::new(
                "fn ",
                TextStyle::new(14.0, (192, 132, 252)).family(FontFamily::Monospace),
            ),
            TextRun::new(
                "main()\n",
                TextStyle::new(14.0, (56, 189, 248)).family(FontFamily::Monospace),
            ),
            TextRun::new(
                line1_suffix,
                TextStyle::new(14.0, (248, 250, 252)).family(FontFamily::Monospace),
            )
            .with_bg(Color::from_rgba8(30, 58, 138, 140)),
        ]
    };

    let runs_v1 = make_runs("    println!(\"v1\");");
    let metrics = engine.measure_rich_text(&runs_v1, TextOverflow::Clip, Some(480.0), 1.0);
    assert_eq!(metrics.line_count, 2);
    assert!(metrics.width > 50.0 && metrics.height > 24.0);

    let lm = engine.rich_line_metrics(rect, &runs_v1, TextAlign::Left, TextOverflow::Clip, 1.0);
    assert_eq!(lm.len(), 2);
    assert_eq!(lm[0].byte_range, 0.."fn main()".len());

    // Sửa chỉ dòng 2 của Rich Text -> dòng 1 (`fn main()`) phải HIT Per-Line Cache!
    let hits_before = engine.line_cache_hits();
    let misses_before = engine.line_cache_misses();
    let runs_v2 = make_runs("    println!(\"v2 updated\");");
    let lm2 = engine.rich_line_metrics(rect, &runs_v2, TextAlign::Left, TextOverflow::Clip, 1.0);
    assert_eq!(lm2.len(), 2);
    assert_eq!(engine.line_cache_hits() - hits_before, 1);
    assert_eq!(engine.line_cache_misses() - misses_before, 1);

    // Hit-test Rich Text trên dòng 2 trả về byte index >= đầu dòng 2
    let idx = engine.index_for_rich_point(
        rect,
        &runs_v2,
        TextAlign::Left,
        TextOverflow::Clip,
        Point {
            x: rect.x + 80.0,
            y: rect.y + lm2[1].top as f64 + 6.0,
        },
        1.0,
    );
    assert!(idx >= lm2[1].byte_range.start && idx <= lm2[1].byte_range.end);
}

#[test]
fn fast_glyph_table_handles_cold_code_lines_vietnamese_align_and_fallback() {
    let mut engine = TextEngine::new();
    let mono = TextStyle::new(13.0, (226, 232, 240)).family(FontFamily::Monospace);
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 900.0,
        height: 40.0,
    };

    // 1. Dòng mã nguồn ASCII + tiếng Việt không vượt max_w phải đi đường cao tốc FastGlyphTable
    let hits0 = engine.fast_path_hits();
    let _ = engine.line_metrics(
        rect,
        "pub fn compute_damage(rect: Rect) -> u64 { // tiếng Việt",
        mono,
        TextAlign::Left,
        1.0,
    );
    assert!(
        engine.fast_path_hits() > hits0,
        "Dòng ASCII/Latin đơn dòng phải hit FastGlyphTable"
    );

    // 2. Multi-run syntax highlighted line (nhiều màu, cùng cỡ chữ) cũng phải hit FastGlyphTable
    let hits1 = engine.fast_path_hits();
    let rich_code = vec![
        TextRun::new("pub fn ", mono.bold(true)),
        TextRun::new(
            "render_frame",
            TextStyle::new(13.0, (56, 189, 248)).family(FontFamily::Monospace),
        ),
        TextRun::new("(cx: &mut PaintCx)", mono.italic(true)),
    ];
    let lm_rich =
        engine.rich_line_metrics(rect, &rich_code, TextAlign::Right, TextOverflow::Clip, 1.0);
    assert_eq!(lm_rich.len(), 1);
    assert!(lm_rich[0].width > 120.0);
    assert!(
        engine.fast_path_hits() > hits1,
        "Multi-run syntax highlighted line phải hit FastGlyphTable"
    );

    // 3. Văn bản vượt max_w phải tự rơi về HarfBuzz word-wrap (không bị cắt hay lỗi)
    let narrow = Rect {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 200.0,
    };
    let hits2 = engine.fast_path_hits();
    let wrapped = engine.line_metrics(
        narrow,
        "Alpha Beta Gamma Delta Epsilon Zeta Eta",
        mono,
        TextAlign::Left,
        1.0,
    );
    assert!(wrapped.len() >= 2, "Chuỗi dài trong 100px phải soft-wrap");
    assert_eq!(
        engine.fast_path_hits(),
        hits2,
        "Dòng cần soft-wrap phải fallback sang HarfBuzz"
    );

    // 4. Chuỗi BiDi / Emoji phải fallback sang HarfBuzz an toàn
    let hits3 = engine.fast_path_hits();
    let bidi = engine.line_metrics(rect, "Hello שלום 🚀", mono, TextAlign::Left, 1.0);
    assert_eq!(bidi.len(), 1);
    assert_eq!(
        engine.fast_path_hits(),
        hits3,
        "BiDi / Emoji phải fallback sang HarfBuzz"
    );

    // 5. TextEngine::with_empty_font_db khởi tạo tức thời không quét font hệ thống
    let fast_start = TextEngine::with_empty_font_db();
    assert!(fast_start.is_font_system_loaded());
    let empty_bytes = TextEngine::with_font_bytes(&[]);
    assert!(empty_bytes.is_font_system_loaded());
}
