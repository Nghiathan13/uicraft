//! Neutral DescriptionList / Property Inspector recipe — 2-column desktop `Key : Value` rows.
//! Spec: `min row h=32 · font=12 · lh=16 · pad=8x8 · r=12` outer surface.
//! Supports 3 overflow behaviors via [`DescriptionOverflow`]:
//! - `Wrap` (default): automatically wraps long values & expands row height (0 row overlap).
//! - `Ellipsis`: single-line truncation with `…`.
//! - `Clip`: single-line clean clip inside cell bounds.
//!
//! Installed via `uicraft add description-list`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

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
    } else if matches!(
        ch,
        'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\''
    ) {
        0.36
    } else if matches!(
        ch,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | 'G' | 'O' | 'Q' | 'D'
    ) {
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
            let sep = if idx == 0 || cur_w == 0.0 {
                0.0
            } else {
                space_w
            };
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
    aria_label: impl Into<String>,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_col(0.0);
    layout.size.width = taffy::Dimension::length(width);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(
            id,
            Role::DescriptionList,
            aria_label.into(),
        ))
        .style(tokens.themed("description_list", ThemeRole::Surface))
}

/// One name–value pair with stable IDs in row, term, definition order.
pub struct DescriptionListEntry<'a> {
    pub ids: [NodeId; 3],
    pub term: &'a str,
    pub definition: &'a str,
}

/// Mount a content-height description list centered vertically in `area`.
///
/// The parent exposes an ordered group for each entry. Each group exposes its term followed by
/// the full definition. Both columns wrap and participate in the enclosing text selection scope.
pub fn mount_description_list(
    tree: &mut UnstyledTree,
    id: NodeId,
    label: &str,
    entries: &[DescriptionListEntry<'_>],
    area: Rect,
    tokens: &GeistTokens,
) {
    let pad_x = f64::from(tokens.pad_x).min(area.width * 0.25);
    let pad_y = f64::from(tokens.pad_y);
    let content_width = (area.width - pad_x * 2.0).max(0.0);
    let gap = f64::from(tokens.gap).min(content_width * 0.25);
    let term_width = ((content_width - gap) / 3.0).min(f64::from(tokens.font_size) * 9.0);
    let definition_width = content_width - term_width - gap;
    let row_heights: Vec<_> = entries
        .iter()
        .map(|entry| {
            wrapped_row_height(
                entry.term,
                entry.definition,
                term_width as f32,
                definition_width as f32,
                tokens,
            ) as f64
        })
        .collect();
    let height: f64 = row_heights.iter().sum();
    let bounds = Rect {
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        height,
        ..area
    };
    tree.add_overlay(
        description_list_container_part(id, label, area.width as f32, tokens),
        bounds,
    );

    let (term_style, definition_style) = description_text_styles(tokens);
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let mut y = bounds.y;
    for (index, (entry, height)) in entries.iter().zip(row_heights).enumerate() {
        let [row, term, definition] = entry.ids;
        let row_bounds = Rect {
            y,
            height,
            ..bounds
        };
        let mut row_part = PartSpec::new(row).semantics(SemanticsNode::new(row, Role::Group, ""));
        if index + 1 < entries.len() {
            let border = tokens.border;
            row_part = row_part.render_slot(move |cx, rect, _| {
                cx.fill_rounded_rect(description_divider(rect, pad_x), 0.0, border);
            });
        }
        tree.add_overlay_child(id, row_part, row_bounds);
        let term_bounds = Rect {
            x: bounds.x + pad_x,
            y: y + pad_y,
            width: term_width,
            height: (height - pad_y * 2.0).max(0.0),
        };
        let term_text = entry.term.to_owned();
        tree.add_overlay_child(
            row,
            PartSpec::new(term)
                .semantics(SemanticsNode::new(term, Role::Term, term_text.clone()))
                .text_part(
                    TextPart::selectable(term_text, term_style, TextAlign::Left, selection)
                        .with_selection_separator("\t"),
                ),
            term_bounds,
        );
        tree.add_overlay_child(
            row,
            PartSpec::new(definition)
                .semantics(SemanticsNode::new(
                    definition,
                    Role::Definition,
                    entry.definition.to_owned(),
                ))
                .text_part(TextPart::selectable(
                    entry.definition.to_owned(),
                    definition_style,
                    TextAlign::Right,
                    selection,
                )),
            Rect {
                x: term_bounds.x + term_width + gap,
                width: definition_width,
                ..term_bounds
            },
        );
        y += height;
    }
}

fn description_text_styles(tokens: &GeistTokens) -> (TextStyle, TextStyle) {
    let line_height = tokens.line_height / tokens.font_size.max(1.0);
    (
        TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
            .line_height(line_height),
        TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
            .weight(500)
            .line_height(line_height),
    )
}

fn wrapped_row_height(
    term: &str,
    definition: &str,
    term_width: f32,
    definition_width: f32,
    tokens: &GeistTokens,
) -> f32 {
    let term_lines = estimate_wrapped_lines(term, term_width, tokens.font_size);
    let definition_lines = estimate_wrapped_lines(definition, definition_width, tokens.font_size);
    let lines = term_lines.max(definition_lines);
    (tokens.pad_y * 2.0 + lines as f32 * tokens.line_height).max(tokens.ctrl_height)
}

fn description_divider(rect: Rect, pad_x: f64) -> Rect {
    Rect {
        x: rect.x + pad_x,
        y: rect.y + rect.height - 1.0,
        width: (rect.width - pad_x * 2.0).max(0.0),
        height: 1.0,
    }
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
            wrapped_row_height(&key_str, &val_str, kw.max(16.0), val_w, tokens)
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
    let row_height = match overflow {
        DescriptionOverflow::Wrap => {
            let (key_style, val_style) = description_text_styles(tokens);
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
    let t = tokens.clone();
    let (key_style, val_style) = description_text_styles(tokens);
    let selectable_value = (overflow == DescriptionOverflow::Wrap).then(|| {
        TextPart::selectable(
            val_str.clone(),
            val_style,
            TextAlign::Right,
            Color::from_rgba8(t.accent.r, t.accent.g, t.accent.b, 92),
        )
        .with_insets(
            f64::from(t.pad_y),
            f64::from(t.pad_x),
            f64::from(t.pad_y),
            f64::from(t.pad_x + key_width + t.gap),
        )
    });

    let row = PartSpec::new(id)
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

            let (key_style, val_style) = if overflow == DescriptionOverflow::Ellipsis {
                (
                    key_style.overflow(TextOverflow::Ellipsis),
                    val_style.overflow(TextOverflow::Ellipsis),
                )
            } else {
                (key_style, val_style)
            };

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

            if overflow == DescriptionOverflow::Clip {
                cx.push_clip(val_rect);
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
                cx.pop_clip();
            } else if overflow == DescriptionOverflow::Ellipsis {
                cx.push_clip(val_rect);
                cx.draw_text_right(val_rect, &val_str, val_style);
                cx.pop_clip();
            }

            if show_divider {
                cx.fill_rounded_rect(description_divider(rect, pad_x), 0.0, t.border);
            }
        });
    match selectable_value {
        Some(text) => row.text_part(text),
        None => row,
    }
}
