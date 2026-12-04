//! Neutral RangeSlider recipe — `h=32 · icon=16` track + proportional range fill + circular thumbs via `PaintCx`.
//! Installed via `uicraft add range-slider`. Override `.style(tokens.themed_only("range_slider", ...))` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn range_slider_style(tokens: &GeistTokens) -> Style {
    tokens.part("range_slider").unwrap_or_else(|| {
        Style::new()
            .base(BoxStyle::new().radius(tokens.icon_size * 0.5))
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

/// Painted rail geometry for [`RangeSlider::handle_event_with_bounds`]. Pass the full control
/// bounds separately so clicks and cancellation work throughout the pointer target.
pub fn range_slider_track_rect(
    bounds: Rect,
    orientation: Orientation,
    tokens: &GeistTokens,
) -> Rect {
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

/// Exact `[low_rect, high_rect]` thumb bounds centered along the painted track for both `Horizontal` and `Vertical` orientations.
pub fn range_slider_thumb_rects(
    slider: &RangeSlider,
    bounds: Rect,
    tokens: &GeistTokens,
) -> [Rect; 2] {
    let (lo, hi) = slider.fractions();
    thumb_rects_for(
        bounds,
        slider.orientation(),
        lo.clamp(0.0, 1.0),
        hi.clamp(0.0, 1.0),
        tokens,
    )
}

fn thumb_rects_for(
    bounds: Rect,
    orientation: Orientation,
    lo: f64,
    hi: f64,
    tokens: &GeistTokens,
) -> [Rect; 2] {
    let hi = hi.clamp(lo, 1.0);
    let track = range_slider_track_rect(bounds, orientation, tokens);
    let thumb_sz = f64::from(tokens.icon_size);
    let thumb_at = |frac: f64| {
        let center = match orientation {
            Orientation::Horizontal => Point {
                x: track.x + track.width * frac,
                y: bounds.y + bounds.height * 0.5,
            },
            Orientation::Vertical => Point {
                x: bounds.x + bounds.width * 0.5,
                y: track.y + track.height * (1.0 - frac),
            },
        };
        Rect {
            x: center.x - thumb_sz * 0.5,
            y: center.y - thumb_sz * 0.5,
            width: thumb_sz,
            height: thumb_sz,
        }
    };
    [thumb_at(lo), thumb_at(hi)]
}

fn paint_track(
    cx: &mut PaintCx<'_>,
    bounds: Rect,
    orientation: Orientation,
    lo: f64,
    hi: f64,
    is_disabled: bool,
    tokens: &GeistTokens,
) {
    let track = range_slider_track_rect(bounds, orientation, tokens);
    let track_rad = (track.width.min(track.height) * 0.5).min(3.0) as f32;
    let (track_bg, track_border, fill_color) = if is_disabled {
        (
            tokens.surface_disabled,
            tokens.border_disabled,
            tokens.fg_disabled,
        )
    } else {
        (tokens.surface, tokens.fg_muted, tokens.primary_bg)
    };

    cx.fill_rounded_rect(track, track_rad, track_bg);
    cx.stroke_rounded_rect(track, track_rad, 1.0, track_border);

    let fill_rect = match orientation {
        Orientation::Horizontal => {
            let x_lo = track.x + track.width * lo;
            let x_hi = track.x + track.width * hi;
            Rect {
                x: x_lo,
                y: track.y,
                width: (x_hi - x_lo).max(0.0),
                height: track.height,
            }
        }
        Orientation::Vertical => {
            let y_hi = track.y + track.height * (1.0 - hi);
            let y_lo = track.y + track.height * (1.0 - lo);
            Rect {
                x: track.x,
                y: y_hi,
                width: track.width,
                height: (y_lo - y_hi).max(0.0),
            }
        }
    };
    let fill_span = match orientation {
        Orientation::Horizontal => fill_rect.width,
        Orientation::Vertical => fill_rect.height,
    };
    if fill_span > 0.5 {
        cx.fill_rounded_rect(fill_rect, track_rad, fill_color);
    }
}

fn paint_thumb(
    cx: &mut PaintCx<'_>,
    thumb_rect: Rect,
    is_disabled: bool,
    is_pressed: bool,
    is_hovered: bool,
    tokens: &GeistTokens,
) {
    let thumb_rad = (thumb_rect.width.min(thumb_rect.height) * 0.5) as f32;
    let (thumb_bg, thumb_border, thumb_border_w) = if is_disabled {
        (tokens.surface_disabled, tokens.fg_disabled, 1.5)
    } else if is_pressed {
        (tokens.surface_pressed, tokens.primary_bg, 2.0)
    } else if is_hovered {
        (tokens.surface_hover, tokens.primary_bg, 2.0)
    } else {
        (tokens.surface_elevated, tokens.primary_bg, 1.5)
    };
    cx.fill_rounded_rect(thumb_rect, thumb_rad, thumb_bg);
    cx.stroke_rounded_rect(thumb_rect, thumb_rad, thumb_border_w, thumb_border);
}

/// Paints only the track rail and active range fill (without thumbs), ready to pair with
/// [`range_slider_thumb_parts`] or [`range_slider_thumb_parts_with_value_text`].
pub fn range_slider_track_part(
    slider: &RangeSlider,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (lo, hi) = slider.fractions();
    let lo = lo.clamp(0.0, 1.0);
    let hi = hi.clamp(lo, 1.0);
    let disabled = slider.is_disabled();
    let orientation = slider.orientation();
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_orientation(orientation)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .render_slot(move |cx, r, state| {
            let is_disabled = disabled || state.is_disabled();
            paint_track(cx, r, orientation, lo, hi, is_disabled, &t);
        })
}

/// Standalone visual range-slider part (track rail + active range fill + both thumbs).
///
/// Prefer [`range_slider_track_part`] paired with [`range_slider_thumb_parts`] when mounting
/// independently focusable WAI-ARIA `role="slider"` thumbs.
pub fn range_slider_part(
    slider: &RangeSlider,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (lo, hi) = slider.fractions();
    let lo = lo.clamp(0.0, 1.0);
    let hi = hi.clamp(lo, 1.0);
    let disabled = slider.is_disabled();
    let dragging = slider.dragging_thumb();
    let orientation = slider.orientation();
    let t = tokens.clone();

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else if dragging.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_orientation(orientation)
                .with_flag(PartStateFlags::PRESSED, dragging.is_some() && !disabled)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .render_slot(move |cx, r, state| {
            let is_disabled = disabled || state.is_disabled();
            paint_track(cx, r, orientation, lo, hi, is_disabled, &t);
            let thumb_rects = thumb_rects_for(r, orientation, lo, hi, &t);
            for (thumb, rect) in [
                (RangeThumb::Low, thumb_rects[0]),
                (RangeThumb::High, thumb_rects[1]),
            ] {
                let is_pressed = !is_disabled && dragging == Some(thumb);
                let is_hovered = !is_disabled && state.flags.contains(PartStateFlags::HOVER);
                paint_thumb(cx, rect, is_disabled, is_pressed, is_hovered, &t);
            }
        })
}

/// Focusable `[low, high]` thumb `PartSpec`s with dynamic WAI-ARIA `Role::Slider` semantics and focus rings.
pub fn range_slider_thumb_parts(
    slider: &RangeSlider,
    low_label: impl Into<Cow<'static, str>>,
    high_label: impl Into<Cow<'static, str>>,
    tokens: &GeistTokens,
) -> [PartSpec; 2] {
    let semantics = slider.semantics_nodes(low_label, high_label, Rect::default(), Rect::default());
    build_thumb_parts(slider, semantics, tokens)
}

/// Focusable `[low, high]` thumb `PartSpec`s with formatted `aria-valuetext` strings.
pub fn range_slider_thumb_parts_with_value_text(
    slider: &RangeSlider,
    low_label: impl Into<Cow<'static, str>>,
    low_value_text: impl Into<Cow<'static, str>>,
    high_label: impl Into<Cow<'static, str>>,
    high_value_text: impl Into<Cow<'static, str>>,
    tokens: &GeistTokens,
) -> [PartSpec; 2] {
    let semantics = slider.semantics_nodes_with_value_text(
        low_label,
        low_value_text,
        high_label,
        high_value_text,
        Rect::default(),
        Rect::default(),
    );
    build_thumb_parts(slider, semantics, tokens)
}

fn build_thumb_parts(
    slider: &RangeSlider,
    semantics: [SemanticsNode; 2],
    tokens: &GeistTokens,
) -> [PartSpec; 2] {
    let [lo_sem, hi_sem] = semantics;
    let disabled = slider.is_disabled();
    let orientation = slider.orientation();
    let dragging = slider.dragging_thumb();
    let thumb_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(tokens.icon_size),
            height: taffy::Dimension::length(tokens.icon_size),
        },
        ..Default::default()
    };
    let style = range_slider_style(tokens);

    let make_thumb = |thumb: RangeThumb, id: NodeId, sem: SemanticsNode| {
        let is_dragging_this = !disabled && dragging == Some(thumb);
        let t = tokens.clone();
        PartSpec::new(id)
            .layout(thumb_layout.clone())
            .interactive(true)
            .cursor(if disabled {
                CursorIcon::NotAllowed
            } else if is_dragging_this {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            })
            .state(
                PartState::new()
                    .with_orientation(orientation)
                    .with_flag(PartStateFlags::PRESSED, is_dragging_this)
                    .with_flag(PartStateFlags::DISABLED, disabled),
            )
            .semantics(sem)
            .style(style.clone())
            .render_slot(move |cx, r, state| {
                let is_disabled = disabled || state.is_disabled();
                let is_pressed = !is_disabled
                    && (is_dragging_this || state.flags.contains(PartStateFlags::PRESSED));
                let is_hovered = !is_disabled && state.flags.contains(PartStateFlags::HOVER);
                paint_thumb(cx, r, is_disabled, is_pressed, is_hovered, &t);
            })
    };

    [
        make_thumb(RangeThumb::Low, slider.low_id(), lo_sem),
        make_thumb(RangeThumb::High, slider.high_id(), hi_sem),
    ]
}
