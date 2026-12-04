//! Static keyboard input notation (`h=20 · font=12 · r=6` in Geist).
//! Installed via `uicraft add kbd`.

use std::borrow::Cow;
use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn kbd_part(id: NodeId, keys: impl Into<String>, width: f32, tokens: &GeistTokens) -> PartSpec {
    let keys = keys.into();
    kbd_part_with_label(id, keys.clone(), keys, width, tokens)
}

pub fn kbd_height(tokens: &GeistTokens) -> f32 {
    tokens.line_height + 4.0
}

pub fn kbd_style(tokens: &GeistTokens) -> Style {
    tokens.themed_only(
        "kbd",
        Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(6.0)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted))
                .font_weight(500)
                .text_align(TextAlign::Center)
                .text_overflow(TextOverflow::Ellipsis),
        ),
    )
}

/// Intrinsic size of a keycap in logical pixels, measured at the paint scale.
pub fn kbd_size(key: &str, tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> Size {
    let style = kbd_style(tokens).resolve(&PartState::new());
    Size {
        width: keycap_width(key, &style, tokens, engine, scale),
        height: f64::from(kbd_height(tokens)),
    }
}

fn keycap_width(
    key: &str,
    style: &BoxStyle,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let padded = text_width(key, style, engine, scale) + 2.0 * f64::from(tokens.pad_x);
    padded.max(f64::from(kbd_height(tokens)))
}

fn text_style(style: &BoxStyle) -> TextStyle {
    TextStyle {
        size: style.font_size.unwrap_or(14.0),
        bold: style.font_bold.unwrap_or(false),
        rgb: style.text_color.unwrap_or((255, 255, 255)),
        family: style.font_family.unwrap_or_default(),
        weight: style.font_weight,
        italic: style.font_italic.unwrap_or(false),
        ..TextStyle::default()
    }
}

fn text_width(text: &str, style: &BoxStyle, engine: &mut TextEngine, scale: f32) -> f64 {
    let scale = scale.max(0.01);
    let align = style.text_align.unwrap_or(TextAlign::Center);
    let metrics = engine.measure_text_aligned(text, text_style(style), align, None, scale);
    (f64::from(metrics.width) * f64::from(scale)).ceil() / f64::from(scale)
}

fn kbd_layout(width: f32, height: f32) -> taffy::Style {
    taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(width),
            height: taffy::Dimension::length(height),
        },
        ..Default::default()
    }
}

/// Supply a spoken equivalent for symbolic or abbreviated keys (e.g. `⌘ K` → `Command plus K`).
pub fn kbd_part_with_label(
    id: NodeId,
    keys: impl Into<String>,
    label: impl Into<String>,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(kbd_layout(width, kbd_height(tokens)))
        .text(keys.into())
        .select_static_text(false)
        .semantics(SemanticsNode::new(id, Role::Label, label.into()))
        .style(kbd_style(tokens))
}

/// A measured row of individual keycaps with one accessible label for the shortcut.
#[derive(Clone)]
pub struct KbdChord {
    keys: Vec<(Cow<'static, str>, f64)>,
    separator: Cow<'static, str>,
    separator_width: f64,
    gap: f64,
    size: Size,
}

impl KbdChord {
    /// Pass an empty separator for adjacent keycaps, as commonly used for macOS shortcuts.
    pub fn measure(
        keys: &[&str],
        separator: &str,
        tokens: &GeistTokens,
        engine: &mut TextEngine,
        scale: f32,
    ) -> Self {
        let style = kbd_style(tokens).resolve(&PartState::new());
        let keys: Vec<_> = keys
            .iter()
            .map(|key| {
                (
                    Cow::Owned((*key).to_owned()),
                    keycap_width(key, &style, tokens, engine, scale),
                )
            })
            .collect();
        let separator_width = text_width(separator, &style, engine, scale);
        let gap = f64::from(tokens.gap) * 0.5;
        let between_keys = if separator.is_empty() {
            gap
        } else {
            separator_width + 2.0 * gap
        };
        let width = keys.iter().map(|(_, width)| width).sum::<f64>()
            + keys.len().saturating_sub(1) as f64 * between_keys;
        Self {
            keys,
            separator: Cow::Owned(separator.to_owned()),
            separator_width,
            gap,
            size: Size {
                width,
                height: f64::from(kbd_height(tokens)),
            },
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn part(&self, id: NodeId, label: impl Into<String>, tokens: &GeistTokens) -> PartSpec {
        let chord = self.clone();
        let style = kbd_style(tokens).resolve(&PartState::new());
        let separator_style = text_style(&style);
        PartSpec::new(id)
            .layout(kbd_layout(self.size.width as f32, self.size.height as f32))
            .semantics(SemanticsNode::new(id, Role::Label, label.into()))
            .render_slot(move |cx, rect, _| {
                cx.push_clip(rect);
                let mut keycap = Rect {
                    x: rect.x + ((rect.width - chord.size.width) * 0.5).max(0.0),
                    y: rect.y + ((rect.height - chord.size.height) * 0.5).max(0.0),
                    height: chord.size.height,
                    ..rect
                };
                for (index, (key, width)) in chord.keys.iter().enumerate() {
                    if index > 0 {
                        keycap.x += chord.gap;
                        if !chord.separator.is_empty() {
                            cx.draw_text_aligned(
                                Rect {
                                    width: chord.separator_width,
                                    ..keycap
                                },
                                chord.separator.clone(),
                                separator_style,
                                TextAlign::Center,
                            );
                            keycap.x += chord.separator_width + chord.gap;
                        }
                    }
                    keycap.width = *width;
                    style.paint(cx, keycap, Some(key.clone()));
                    keycap.x += width;
                }
                cx.pop_clip();
            })
    }
}
