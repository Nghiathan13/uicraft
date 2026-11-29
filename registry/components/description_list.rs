//! Neutral DescriptionList / Property Inspector recipe — 2-column desktop `Key : Value` rows.
//! Spec: `min row h=32 · font=12 · lh=16 · pad=8x8 · r=12` outer surface.
//! Supports 3 overflow behaviors via [`DescriptionOverflow`]:
//! - `Wrap` (default): automatically wraps long values & expands row height (0 row overlap).
//! - `Ellipsis`: single-line truncation with `…`.
//! - `Clip`: single-line clean clip inside cell bounds.
//! Installed via `uicraft add description-list`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

/// How overflowing cell text behaves when a `DescriptionList` column runs out of horizontal space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DescriptionOverflow {
    /// Wrap text across multiple lines and expand row height automatically (default).
    #[default]
    Wrap,
    /// Keep single-line `ctrl_height` and truncate overflowing text with `…`.
    Ellipsis,
    /// Keep single-line `ctrl_height` and hide overflowing text cleanly inside the cell clip rect.
    Clip,
}

fn char_width_em(ch: char) -> f32 {
    if ch == ' ' {
        0.30
    } else if matches!(ch, 'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\'') {
        0.36
    } else if matches!(ch, 'm' | 'w' | 'M' | 'W' | '@' | '%' | 'G' | 'O' | 'Q' | 'D') {
        0.82
    } else if ch.is_ascii_uppercase() {
        0.68
    } else if ch.is_ascii() {
        0.58
    } else if (ch as u32) >= 0x2E80 {
        1.0
    } else {
        0.64
    }
}

fn estimate_text_width(text: &str, font_size: f32) -> f32 {
    text.chars().map(char_width_em).sum::<f32>() * font_size
}

/// Conservative word/glyph-wrap line count estimator (keeps 0 overlap even without `&mut TextEngine`).
pub fn estimate_wrapped_lines(text: &str, max_width: f32, font_size: f32) -> usize {
    if text.is_empty() {
        return 1;
    }
    // Leave small safety margin (~6%) so slightly wider OS fonts never overflow the estimated row height.
    let usable = (max_width * 0.94).max(font_size);
    let space_w = char_width_em(' ') * font_size;
    let mut total_lines = 0usize;

    for para in text.split('\n') {
        if para.is_empty() {
            total_lines += 1;
            continue;
        }
        let mut lines = 1usize;
        let mut cur_w = 0.0_f32;
        for (idx, word) in para.split(' ').enumerate() {
            let word_w = estimate_text_width(word, font_size);
            let sep = if idx == 0 || cur_w == 0.0 { 0.0 } else { space_w };
            if cur_w > 0.0 && cur_w + sep + word_w > usable {
                lines += 1;
                cur_w = 0.0;
            }
            if word_w <= usable {
                cur_w += if cur_w > 0.0 { space_w } else { 0.0 } + word_w;
            } else {
                // Break long unspaced token (e.g. path, hash, PCI ID) across lines by glyph width.
                let mut w_acc = 0.0_f32;
                for ch in word.chars() {
                    let cw = char_width_em(ch) * font_size;
                    if w_acc + cw > usable && w_acc > 0.0 {
                        lines += 1;
                        w_acc = cw;
                    } else {
                        w_acc += cw;
                    }
                }
                cur_w = w_acc;
            }
        }
        total_lines += lines;
    }
    total_lines.max(1)
}

pub fn description_list_container_part(
    id: NodeId,
    aria_label: &'static str,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_col(0.0);
    layout.size.width = taffy::Dimension::length(width);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Region, aria_label))
        .style(tokens.surface_style())
}

/// Standard 2-column `Key : Value` row using the default [`DescriptionOverflow::Wrap`] mode
/// (automatically expands row height when text wraps so rows never overlap).
pub fn description_list_row_part(
    id: NodeId,
    key: impl Into<String>,
    value: impl Into<String>,
    key_width: f32,
    total_width: f32,
    show_divider: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    description_list_row_part_with_overflow(
        id,
        key,
        value,
        key_width,
        total_width,
        show_divider,
        DescriptionOverflow::default(),
        tokens,
    )
}

/// 2-column `Key : Value` row with explicit [`DescriptionOverflow`] (`Wrap` / `Ellipsis` / `Clip`).
#[allow(clippy::too_many_arguments)]
pub fn description_list_row_part_with_overflow(
    id: NodeId,
    key: impl Into<String>,
    value: impl Into<String>,
    key_width: f32,
    total_width: f32,
    show_divider: bool,
    overflow: DescriptionOverflow,
    tokens: &GeistTokens,
) -> PartSpec {
    let key_str = key.into();
    let val_str = value.into();
    let pad_x = tokens.pad_x;
    let kw = key_width.min((total_width - pad_x * 2.0).max(0.0));
    let val_w = (total_width - pad_x * 2.0 - kw - tokens.gap).max(16.0);

    let row_height = match overflow {
        DescriptionOverflow::Wrap => {
            let key_lines = estimate_wrapped_lines(&key_str, kw.max(16.0), tokens.font_size);
            let val_lines = estimate_wrapped_lines(&val_str, val_w, tokens.font_size);
            let lines = key_lines.max(val_lines);
            (tokens.pad_y * 2.0 + lines as f32 * tokens.line_height).max(tokens.ctrl_height)
        }
        DescriptionOverflow::Ellipsis | DescriptionOverflow::Clip => tokens.ctrl_height,
    };

    build_description_row_part(
        id,
        key_str,
        val_str,
        key_width,
        total_width,
        row_height,
        show_divider,
        overflow,
        tokens,
    )
}

/// Pixel-exact variant of [`description_list_row_part_with_overflow`] that measures wrapped height
/// directly via [`TextEngine::measure_text`].
#[allow(clippy::too_many_arguments)]
pub fn description_list_row_part_measured(
    id: NodeId,
    key: impl Into<String>,
    value: impl Into<String>,
    key_width: f32,
    total_width: f32,
    show_divider: bool,
    overflow: DescriptionOverflow,
    text_engine: &mut TextEngine,
    tokens: &GeistTokens,
) -> PartSpec {
    let key_str = key.into();
    let val_str = value.into();
    let pad_x = tokens.pad_x;
    let kw = key_width.min((total_width - pad_x * 2.0).max(0.0));
    let val_w = (total_width - pad_x * 2.0 - kw - tokens.gap).max(16.0);
    let lh_ratio = tokens.line_height / tokens.font_size.max(1.0);

    let row_height = match overflow {
        DescriptionOverflow::Wrap => {
            let key_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
                .line_height(lh_ratio);
            let val_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
                .weight(500)
                .line_height(lh_ratio);
            let km = text_engine.measure_text(&key_str, key_style, Some(kw.max(16.0)), 1.0);
            let vm = text_engine.measure_text(&val_str, val_style, Some(val_w), 1.0);
            let text_h = km.height.max(vm.height);
            (tokens.pad_y * 2.0 + text_h.ceil()).max(tokens.ctrl_height)
        }
        DescriptionOverflow::Ellipsis | DescriptionOverflow::Clip => tokens.ctrl_height,
    };

    build_description_row_part(
        id,
        key_str,
        val_str,
        key_width,
        total_width,
        row_height,
        show_divider,
        overflow,
        tokens,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_description_row_part(
    id: NodeId,
    key_str: String,
    val_str: String,
    key_width: f32,
    total_width: f32,
    row_height: f32,
    show_divider: bool,
    overflow: DescriptionOverflow,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = *tokens;

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(total_width),
                height: taffy::Dimension::length(row_height),
            },
            ..Default::default()
        })
        .semantics(SemanticsNode::new(
            id,
            Role::Group,
            format!("{key_str}: {val_str}"),
        ))
        .render_slot(move |cx, rect, _| {
            let pad_x = t.pad_x as f64;
            let pad_y = t.pad_y as f64;
            let lh = t.line_height as f64;
            let lh_ratio = t.line_height / t.font_size.max(1.0);
            let kw = (key_width as f64).min((rect.width - pad_x * 2.0).max(0.0));
            let val_x = rect.x + pad_x + kw + t.gap as f64;
            let val_w = (rect.x + rect.width - val_x - pad_x).max(0.0);

            let (text_y, box_h) = match overflow {
                DescriptionOverflow::Wrap => (rect.y + pad_y, (rect.height - pad_y * 2.0).max(lh)),
                DescriptionOverflow::Ellipsis | DescriptionOverflow::Clip => {
                    (rect.y + ((rect.height - lh) * 0.5).round(), lh)
                }
            };

            let key_rect = Rect {
                x: rect.x + pad_x,
                y: text_y,
                width: kw,
                height: box_h,
            };
            let val_rect = Rect {
                x: val_x,
                y: text_y,
                width: val_w,
                height: box_h,
            };

            let mut key_style =
                TextStyle::new(t.font_size, GeistTokens::rgb(t.fg_muted)).line_height(lh_ratio);
            let mut val_style = TextStyle::new(t.font_size, GeistTokens::rgb(t.fg))
                .weight(500)
                .line_height(lh_ratio);

            if overflow == DescriptionOverflow::Ellipsis {
                key_style = key_style.overflow(TextOverflow::Ellipsis);
                val_style = val_style.overflow(TextOverflow::Ellipsis);
            }

            cx.push_clip(key_rect);
            if overflow == DescriptionOverflow::Clip {
                cx.draw_text_left(
                    Rect {
                        width: 10_000.0,
                        ..key_rect
                    },
                    &key_str,
                    key_style,
                );
            } else {
                cx.draw_text_left(key_rect, &key_str, key_style);
            }
            cx.pop_clip();

            cx.push_clip(val_rect);
            if overflow == DescriptionOverflow::Clip {
                let fits = estimate_text_width(&val_str, t.font_size) <= val_w as f32;
                if fits {
                    cx.draw_text_right(val_rect, &val_str, val_style);
                } else {
                    cx.draw_text_left(
                        Rect {
                            width: 10_000.0,
                            ..val_rect
                        },
                        &val_str,
                        val_style,
                    );
                }
            } else {
                cx.draw_text_right(val_rect, &val_str, val_style);
            }
            cx.pop_clip();

            if show_divider {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + pad_x,
                        y: rect.y + rect.height - 1.0,
                        width: (rect.width - pad_x * 2.0).max(0.0),
                        height: 1.0,
                    },
                    0.0,
                    t.border,
                );
            }
        })
}
