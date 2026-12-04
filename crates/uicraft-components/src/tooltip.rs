//! Neutral Tooltip recipe — compact anchored floating hint (`font=12 · r=8`).
//! Installed via `uicraft add tooltip`. Override `.style(tokens.themed_only("tooltip", ...))` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tooltip_style(tokens: &GeistTokens) -> Style {
    let bg = tokens.surface_elevated;
    let fg = if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal)
        || contrast_ratio(tokens.fg, bg) >= contrast_ratio(tokens.primary_fg, bg)
    {
        tokens.fg
    } else {
        tokens.primary_fg
    };
    tokens.themed_only(
        "tooltip",
        Style::new().base(
            BoxStyle::new()
                .bg(bg)
                .border(1.0, tokens.border_strong)
                .radius(tokens.radius_ctrl)
                .shadow(12.0, 0.0, 4.0, Color::from_rgba8(0, 0, 0, 120))
                .text(tokens.font_size, false, GeistTokens::rgb(fg)),
        ),
    )
}

/// Natural compact floating hint size for `text`, preventing clipping across DPI scales.
pub fn measure_tooltip_size(
    text: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Size {
    measure_tooltip(
        text,
        tokens,
        engine,
        scale,
        Size {
            width: f64::INFINITY,
            height: f64::INFINITY,
        },
    )
}

/// Measure wrapped content at the width actually available to the tooltip.
pub fn measure_tooltip_size_for_viewport(
    tooltip: &Tooltip,
    text: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
    viewport: Size,
) -> Size {
    measure_tooltip(
        text,
        tokens,
        engine,
        scale,
        tooltip.available_popup_size(viewport),
    )
}

fn tooltip_text_style(resolved: &BoxStyle, font_size: f32, foreground: (u8, u8, u8)) -> TextStyle {
    TextStyle {
        size: resolved.font_size.unwrap_or(font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        rgb: resolved.text_color.unwrap_or(foreground),
        underline: resolved.text_underline.unwrap_or(false),
        strikethrough: resolved.text_strikethrough.unwrap_or(false),
        subpixel: resolved.subpixel.unwrap_or_default(),
        overflow: resolved.text_overflow.unwrap_or(TextOverflow::Ellipsis),
        ..TextStyle::default()
    }
}

fn measure_tooltip(
    text: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
    available: Size,
) -> Size {
    let resolved = tooltip_style(tokens).resolve(&PartState::new());
    let align = resolved.text_align.unwrap_or(TextAlign::Center);
    let text_style = tooltip_text_style(&resolved, tokens.font_size, GeistTokens::rgb(tokens.fg));
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let round_up = |length: f32| (f64::from(length) * pixel_scale).ceil() / pixel_scale;
    let pad_x = f64::from(tokens.pad_x);
    let natural = engine.measure_text_aligned(text, text_style, align, None, scale);
    let preferred_width = (round_up(natural.width) + 2.0 * pad_x).ceil();
    let width = preferred_width.min(available.width);
    let metrics = if width < preferred_width {
        let content_width = ((width - 2.0 * pad_x) * pixel_scale).floor().max(1.0) / pixel_scale;
        engine.measure_text_aligned(text, text_style, align, Some(content_width as f32), scale)
    } else {
        natural
    };
    let height = (round_up(metrics.height).max(f64::from(tokens.line_height))
        + f64::from(tokens.pad_y))
    .ceil();
    Size {
        width,
        height: height.min(available.height),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_tooltip(
    tree: &mut UnstyledTree,
    tooltip: &Tooltip,
    tooltip_id: NodeId,
    text: impl Into<Cow<'static, str>>,
    anchor: Rect,
    size: Size,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !tooltip.is_open() {
        return;
    }
    let text = text.into();
    let pos = tooltip.compute_popup_rect(anchor, size, viewport);
    let style = tooltip_style(tokens);
    let text_style = style.clone();
    let font_size = tokens.font_size;
    let foreground = GeistTokens::rgb(tokens.fg);
    let pad_x = f64::from(tokens.pad_x);
    let pad_y = f64::from(tokens.pad_y) * 0.5;
    let label = text.clone();
    let mut spec = PartSpec::new(tooltip_id)
        .z_index(35)
        .interactive(true)
        .cursor(CursorIcon::Default)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let content = Rect {
                x: rect.x + pad_x,
                y: rect.y + pad_y,
                width: (rect.width - 2.0 * pad_x).max(0.0),
                height: (rect.height - 2.0 * pad_y).max(0.0),
            };
            let resolved = text_style.resolve(state);
            let align = resolved.text_align.unwrap_or(TextAlign::Center);
            let text = tooltip_text_style(&resolved, font_size, foreground);
            cx.push_clip(content);
            cx.draw_text_aligned(content, label.clone(), text, align);
            cx.pop_clip();
        });
    if let Some(mut sem) = tooltip.semantics_node(text, pos.rect) {
        sem.id = tooltip_id;
        spec = spec.semantics(sem);
    }
    tree.add_overlay(spec, pos.rect);
}
