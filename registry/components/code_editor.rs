//! Geist CodeEditor recipe — Rope-backed virtual code editor with Geist syntax palette.
//! Installed via `uicraft add code-editor`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn geist_syntax_rgb(kind: SyntaxTokenKind, tokens: &GeistTokens) -> (u8, u8, u8) {
    match kind {
        SyntaxTokenKind::Keyword => (192, 132, 252),
        SyntaxTokenKind::StringLit => (134, 239, 172),
        SyntaxTokenKind::NumberLit => (253, 186, 116),
        SyntaxTokenKind::Comment => GeistTokens::rgb(tokens.fg_muted),
        SyntaxTokenKind::TypeName => (125, 211, 252),
        SyntaxTokenKind::Function => (147, 197, 253),
        SyntaxTokenKind::Macro => (244, 114, 182),
        SyntaxTokenKind::Attribute => (250, 204, 21),
        SyntaxTokenKind::Operator => GeistTokens::rgb(tokens.fg_muted),
        SyntaxTokenKind::Plain => GeistTokens::rgb(tokens.fg),
    }
}

/// Paints a virtualized `CodeEditor` viewport with Rust syntax highlighting and Geist tokens.
pub fn paint_geist_code_editor(
    cx: &mut PaintCx<'_>,
    text_engine: &mut TextEngine,
    editor: &CodeEditor,
    highlighter: &mut dyn SyntaxHighlighter,
    rect: Rect,
    line_height: f64,
    tokens: &GeistTokens,
) {
    cx.fill_rounded_rect(rect, tokens.radius_card, tokens.surface);
    cx.stroke_rounded_rect(rect, tokens.radius_card, 1.0, tokens.border);

    let font_style = TextStyle {
        size: 13.5,
        rgb: GeistTokens::rgb(tokens.fg),
        family: FontFamily::Monospace,
        subpixel: SubpixelMode::Rgb,
        ..TextStyle::default()
    };

    let visible = editor.visible_lines(rect.height, 2);
    let lines: Vec<VirtualCodeLine> = visible
        .into_iter()
        .map(|vl| {
            let spans = highlighter.highlight_line(vl.line_index, &vl.text);
            let mut runs = Vec::new();
            let mut pos = 0usize;
            for span in spans {
                if span.start > pos {
                    runs.push(TextRun::new(
                        vl.text[pos..span.start].to_string(),
                        font_style,
                    ));
                }
                let rgb = geist_syntax_rgb(span.kind, tokens);
                runs.push(TextRun::new(
                    vl.text[span.start..span.end].to_string(),
                    TextStyle { rgb, ..font_style },
                ));
                pos = span.end;
            }
            if pos < vl.text.len() {
                runs.push(TextRun::new(vl.text[pos..].to_string(), font_style));
            }
            VirtualCodeLine {
                line_index: vl.line_index,
                byte_start: vl.byte_start,
                byte_end: vl.byte_end,
                text: vl.text,
                runs,
            }
        })
        .collect();

    let cursors: Vec<(usize, usize)> = editor.cursors().iter().map(|c| (c.anchor, c.head)).collect();

    let _ = paint_virtual_code_lines_wrapped(
        cx,
        text_engine,
        rect,
        &lines,
        editor.scroll_y(),
        &cursors,
        editor.is_caret_visible(),
        VirtualCodePaintStyle {
            font_style,
            line_height,
            show_line_numbers: true,
            gutter_width: 48.0,
            gutter_bg: tokens.surface_elevated,
            line_number_rgb: GeistTokens::rgb(tokens.fg_muted),
            active_line_bg: Color::from_rgba8(255, 255, 255, 14),
            selection_color: Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92),
            caret_color: tokens.fg,
            caret_width: 2.0,
        },
        editor.has_soft_wrap(),
        1.0,
    );
}
