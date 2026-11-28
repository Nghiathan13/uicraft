//! Neutral Slider recipe — `h=32 · r=8` track + proportional fill + thumb via `PaintCx`.
//! Installed via `uicraft add slider`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn slider_part(
    slider: &Slider,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let frac = slider.fraction().clamp(0.0, 1.0);
    let dragging = slider.is_dragging();
    let t = *tokens;

    PartSpec::new(slider.id())
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging))
        .semantics(slider.semantics_node(label, Rect::default()))
        .style(
            Style::new().when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            ),
        )
        .render_slot(move |cx, r, state| {
            let track_h = 6.0;
            let track_y = r.y + (r.height - track_h) * 0.5;
            let track = Rect {
                x: r.x + 8.0,
                y: track_y,
                width: (r.width - 16.0).max(1.0),
                height: track_h,
            };
            cx.fill_rounded_rect(track, 3.0, t.surface_elevated);
            cx.stroke_rounded_rect(track, 3.0, 1.0, t.border);

            let fill_w = (track.width * frac).max(0.0);
            if fill_w > 0.5 {
                cx.fill_rounded_rect(
                    Rect {
                        width: fill_w,
                        ..track
                    },
                    3.0,
                    t.fg_muted,
                );
            }

            let thumb_sz = t.icon_size as f64;
            let thumb_x = track.x + fill_w - thumb_sz * 0.5;
            let thumb_y = r.y + (r.height - thumb_sz) * 0.5;
            let thumb_bg = if dragging || state.flags.contains(PartStateFlags::PRESSED) {
                t.surface_active
            } else if state.flags.contains(PartStateFlags::HOVER) {
                t.surface_hover
            } else {
                t.surface_elevated
            };
            let thumb_rect = Rect {
                x: thumb_x,
                y: thumb_y,
                width: thumb_sz,
                height: thumb_sz,
            };
            cx.fill_rounded_rect(thumb_rect, (thumb_sz * 0.5) as f32, thumb_bg);
            cx.stroke_rounded_rect(thumb_rect, (thumb_sz * 0.5) as f32, 1.0, t.border_active);
        })
}
