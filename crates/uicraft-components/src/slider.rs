//! Neutral Slider recipe — `h=32 · r=8` track + proportional fill + 16px thumb via `PaintCx`.
//! Installed via `uicraft add slider`. Use `[parts.slider]` to customize the shared theme.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn slider_style(tokens: &GeistTokens) -> Style {
    tokens.part("slider").unwrap_or_else(|| {
        Style::new()
            .base(BoxStyle::new().radius(tokens.radius_ctrl))
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            )
            .when(
                PartStateFlags::DISABLED,
                BoxStyle::new().focus_ring(0.0, 0.0, tokens.border_disabled),
            )
    })
}

/// Exact painted track geometry shared with [`Slider::handle_event`] so pointer hit positions align 1:1 with the thumb center.
pub fn slider_track_rect(bounds: Rect, orientation: Orientation, tokens: &GeistTokens) -> Rect {
    let thumb_sz = f64::from(tokens.icon_size);
    let inset = thumb_sz * 0.5;
    match orientation {
        Orientation::Horizontal => {
            let track_h = 6.0_f64.min(bounds.height.max(1.0));
            Rect {
                x: bounds.x + inset,
                y: bounds.y + (bounds.height - track_h) * 0.5,
                width: (bounds.width - thumb_sz).max(1.0),
                height: track_h,
            }
        }
        Orientation::Vertical => {
            let track_w = 6.0_f64.min(bounds.width.max(1.0));
            Rect {
                x: bounds.x + (bounds.width - track_w) * 0.5,
                y: bounds.y + inset,
                width: track_w,
                height: (bounds.height - thumb_sz).max(1.0),
            }
        }
    }
}

/// Route pointer events with the same track and target geometry used by the slider part.
pub fn handle_slider_event(
    slider: &mut Slider,
    event: &InputEvent,
    bounds: Rect,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    let track = slider_track_rect(bounds, slider.orientation(), tokens);
    slider.handle_event_with_bounds(event, track, bounds)
}

pub fn slider_part(
    slider: &Slider,
    label: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    build_slider_part(
        slider,
        slider.semantics_node(label, Rect::default()),
        layout,
        tokens,
    )
}

pub fn slider_part_with_value_text(
    slider: &Slider,
    label: impl Into<Cow<'static, str>>,
    value_text: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    build_slider_part(
        slider,
        slider.semantics_node_with_value_text(label, value_text, Rect::default()),
        layout,
        tokens,
    )
}

fn build_slider_part(
    slider: &Slider,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let frac = slider.fraction().clamp(0.0, 1.0);
    let dragging = slider.is_dragging();
    let disabled = slider.is_disabled();
    let orientation = slider.orientation();
    let t = tokens.clone();
    let style = slider_style(tokens);

    PartSpec::new(slider.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        })
        .state(
            PartState::new()
                .with_orientation(orientation)
                .with_flag(PartStateFlags::PRESSED, dragging && !disabled)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .render_slot(move |cx, r, state| {
            let is_disabled = disabled || state.is_disabled();
            let is_pressed =
                !is_disabled && (dragging || state.flags.contains(PartStateFlags::PRESSED));
            let mut base_style = style.resolve(state);
            let ring_width = base_style.focus_ring_width.take();
            base_style.paint(cx, r, None);
            let track = slider_track_rect(r, orientation, &t);
            let track_rad = (track.width.min(track.height) * 0.5).min(3.0) as f32;

            let (track_bg, track_border, fill_color) = if is_disabled {
                (t.surface_disabled, t.border_disabled, t.fg_disabled)
            } else {
                (t.surface, t.fg_muted, t.primary_bg)
            };

            cx.fill_rounded_rect(track, track_rad, track_bg);
            cx.stroke_rounded_rect(track, track_rad, 1.0, track_border);

            let thumb_sz = f64::from(t.icon_size);
            let (fill_rect, thumb_center) = match orientation {
                Orientation::Horizontal => {
                    let fill_w = (track.width * frac).max(0.0);
                    (
                        Rect {
                            width: fill_w,
                            ..track
                        },
                        Point {
                            x: track.x + fill_w,
                            y: r.y + r.height * 0.5,
                        },
                    )
                }
                Orientation::Vertical => {
                    let fill_h = (track.height * frac).max(0.0);
                    (
                        Rect {
                            y: track.y + track.height - fill_h,
                            height: fill_h,
                            ..track
                        },
                        Point {
                            x: r.x + r.width * 0.5,
                            y: track.y + track.height - fill_h,
                        },
                    )
                }
            };
            let fill_span = match orientation {
                Orientation::Horizontal => fill_rect.width,
                Orientation::Vertical => fill_rect.height,
            };
            if fill_span > 0.5 {
                cx.fill_rounded_rect(fill_rect, track_rad, fill_color);
            }

            let thumb_rect = Rect {
                x: thumb_center.x - thumb_sz * 0.5,
                y: thumb_center.y - thumb_sz * 0.5,
                width: thumb_sz,
                height: thumb_sz,
            };
            let thumb_rad = (thumb_sz * 0.5) as f32;
            let (thumb_bg, thumb_border, thumb_border_w) = if is_disabled {
                (t.surface_disabled, t.fg_disabled, 1.5)
            } else if is_pressed {
                (t.surface_pressed, t.primary_bg, 2.0)
            } else if state.flags.contains(PartStateFlags::HOVER) {
                (t.surface_hover, t.primary_bg, 2.0)
            } else {
                (t.surface_elevated, t.primary_bg, 1.5)
            };
            cx.fill_rounded_rect(thumb_rect, thumb_rad, thumb_bg);
            cx.stroke_rounded_rect(thumb_rect, thumb_rad, thumb_border_w, thumb_border);
            if !is_disabled
                && let (Some(width), Some(color)) = (ring_width, base_style.focus_ring_color)
                && width > 0.0
            {
                BoxStyle::new()
                    .radius(thumb_rad)
                    .focus_ring(width, base_style.focus_ring_offset.unwrap_or(2.0), color)
                    .paint(cx, thumb_rect, None);
            }
        })
}
