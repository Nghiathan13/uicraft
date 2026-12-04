//! Neutral Switch recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add switch`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn switch_style(tokens: &GeistTokens) -> Style {
    tokens.part("switch").unwrap_or_else(|| {
        tokens.switch_style().when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
    })
}

pub fn switch_part(
    switch: &Switch,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = switch.is_disabled();
    let fg = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let text = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(fg)
    };
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let track_height = f64::from(tokens.icon_size);
    let line_height = f64::from(tokens.line_height);
    let on_colors = (tokens.primary_bg, tokens.primary_fg);
    let off_colors = (tokens.fg_muted, tokens.surface_elevated);
    let disabled_colors = (tokens.border_disabled, tokens.fg_disabled);

    PartSpec::new(switch.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::CHECKED, switch.is_on())
                .with_flag(PartStateFlags::PRESSED, switch.is_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(switch.semantics_node(label, Rect::default()))
        .style(switch_style(tokens))
        .render_slot(move |cx, rect, state| {
            let available = (rect.width - 2.0 * pad).max(0.0);
            let height = track_height.min(rect.height).min(available / 1.75);
            let track = Rect {
                x: rect.x + pad,
                y: rect.y + (rect.height - height) * 0.5,
                width: height * 1.75,
                height,
            };
            let inset = height * 0.125;
            let diameter = height - 2.0 * inset;
            let on = state.is_checked();
            let thumb = Rect {
                x: if on {
                    track.x + track.width - inset - diameter
                } else {
                    track.x + inset
                },
                y: track.y + inset,
                width: diameter,
                height: diameter,
            };
            let (track_color, thumb_color) = if disabled {
                disabled_colors
            } else if on {
                on_colors
            } else {
                off_colors
            };
            cx.fill_rounded_rect(track, (height * 0.5) as f32, track_color);
            cx.fill_rounded_rect(thumb, (diameter * 0.5) as f32, thumb_color);

            let label_height = line_height.min(rect.height);
            cx.draw_text_left_cow(
                Rect {
                    x: track.x + track.width + gap,
                    y: rect.y + (rect.height - label_height) * 0.5,
                    width: (available - track.width - gap).max(0.0),
                    height: label_height,
                },
                label,
                text,
            );
        })
}
