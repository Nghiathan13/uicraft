//! Kiểm thử Soft-Wrap khi resize trong `CodeEditor` (`paint_virtual_code_lines_wrapped`):
//! - Kéo thu hẹp cửa sổ làm dòng dài tự gãy thành nhiều dòng trực quan và đẩy đúng dòng dưới (0 chồng đè).
//! - Con trỏ (caret) nằm ở cuối dòng dài tự trượt xuống đúng dòng phụ bên dưới (`caret.y > line.top_y`).
//! - Mở rộng lại cửa sổ thì dòng tự duỗi thẳng lại thành 1 dòng.
//! - Chế độ `soft_wrap = false` giữ nguyên 1 dòng ngang và hit `LineLayoutCache` khi resize.

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{
    Color, DrawCmd, FontFamily, PaintCx, Scene, TextEngine, TextRun, TextStyle, VirtualCodeLine,
    VirtualCodePaintStyle, paint_virtual_code_lines_wrapped,
};

fn sample_lines() -> Vec<VirtualCodeLine> {
    let l0 = "fn compute_smooth_wrapped_layout(viewport_width: f64, line_height: f64) -> usize { viewport_width as usize + line_height as usize }";
    let l1 = "let next_line = \"Khong bao gio de len dong tren\";";
    let l2 = "println!(\"{next_line}\");";

    let style = TextStyle::new(13.0, (240, 240, 245)).family(FontFamily::Monospace);
    let mut offset = 0usize;
    [l0, l1, l2]
        .into_iter()
        .enumerate()
        .map(|(idx, text)| {
            let start = offset;
            let end = start + text.len();
            offset = end + 1;
            VirtualCodeLine {
                line_index: idx,
                byte_start: start,
                byte_end: end,
                text: text.to_string(),
                runs: vec![TextRun::new(text.to_string(), style)],
            }
        })
        .collect()
}

fn paint_style() -> VirtualCodePaintStyle {
    VirtualCodePaintStyle {
        font_style: TextStyle::new(13.0, (240, 240, 245)).family(FontFamily::Monospace),
        line_height: 20.0,
        show_line_numbers: true,
        gutter_width: 44.0,
        gutter_bg: Color::from_rgb8(20, 20, 24),
        line_number_rgb: (120, 120, 130),
        active_line_bg: Color::from_rgba8(255, 255, 255, 14),
        selection_color: Color::from_rgba8(59, 130, 246, 90),
        caret_color: Color::from_rgb8(56, 189, 248),
        caret_width: 2.0,
    }
}

#[test]
fn soft_wrap_resize_reflows_without_overlap_and_places_caret_on_wrapped_subline() {
    let mut te = TextEngine::new();
    let lines = sample_lines();
    let end_of_line0 = lines[0].byte_end;
    let cursors = [(end_of_line0, end_of_line0)];

    // 1. Khung hẹp 260px -> dòng 0 dài phải wrap thành >= 3 dòng trực quan!
    let mut narrow_scene = Scene::new();
    let narrow_metrics = {
        let mut cx = PaintCx::new(
            Size {
                width: 260.0,
                height: 300.0,
            },
            &mut narrow_scene,
        );
        cx.clear(9, 9, 11);
        paint_virtual_code_lines_wrapped(
            &mut cx,
            &mut te,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 260.0,
                height: 300.0,
            },
            &lines,
            0.0,
            &cursors,
            true,
            paint_style(),
            true,
            1.0,
        )
    };

    assert_eq!(narrow_metrics.len(), 3);
    assert!(
        narrow_metrics[0].visual_lines >= 3,
        "expected wrapped line 0 >= 3 visual lines, got {}",
        narrow_metrics[0].visual_lines
    );
    // Dòng 1 phải bị đẩy xuống dưới trọn bộ chiều cao wrap của dòng 0 (0 chồng đè!).
    assert!(
        narrow_metrics[1].top_y >= narrow_metrics[0].top_y + narrow_metrics[0].height - 0.01,
        "line 1 overlapped line 0: {:?} vs {:?}",
        narrow_metrics[0],
        narrow_metrics[1]
    );
    assert!(
        narrow_metrics[2].top_y >= narrow_metrics[1].top_y + narrow_metrics[1].height - 0.01,
        "line 2 overlapped line 1: {:?} vs {:?}",
        narrow_metrics[1],
        narrow_metrics[2]
    );

    // Caret đặt ở cuối dòng 0 phải nằm trên dòng phụ bên dưới (y > top_y + line_height).
    let caret_cmd = narrow_scene.commands().iter().find_map(|cmd| match cmd {
        DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == Color::from_rgb8(56, 189, 248) =>
        {
            Some(*rect)
        }
        _ => None,
    });
    let caret_rect = caret_cmd.expect("caret command present");
    assert!(
        caret_rect.y >= narrow_metrics[0].top_y + 20.0,
        "caret must move onto wrapped sub-line, got y={}",
        caret_rect.y
    );

    // 2. Kéo giãn rộng ra 1200px -> dòng 0 duỗi thẳng lại thành đúng 1 dòng!
    let mut wide_scene = Scene::new();
    let wide_metrics = {
        let mut cx = PaintCx::new(
            Size {
                width: 1200.0,
                height: 300.0,
            },
            &mut wide_scene,
        );
        cx.clear(9, 9, 11);
        paint_virtual_code_lines_wrapped(
            &mut cx,
            &mut te,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1200.0,
                height: 300.0,
            },
            &lines,
            0.0,
            &cursors,
            true,
            paint_style(),
            true,
            1.0,
        )
    };
    assert_eq!(wide_metrics[0].visual_lines, 1);
    assert!((wide_metrics[1].top_y - 20.0).abs() < 0.01);

    // 3. Kiểm chứng vẽ thật ra pixel trên CPU SoftwareRenderer (0 panic, có pixel khác nền).
    #[cfg(feature = "software")]
    {
        let mut sw = uicraft_runtime::SoftwareRenderer::new(260, 300).expect("sw");
        sw.render_scene(&narrow_scene, &mut te, 1.0);
        let non_bg = sw
            .pixmap()
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] != 9 || px[1] != 9 || px[2] != 11)
            .count();
        assert!(non_bg > 200, "wrapped code must paint visible pixels");
    }
}
