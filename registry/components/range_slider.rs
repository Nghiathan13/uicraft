//! Neutral RangeSlider recipe — dual-thumb track (`h=32 · icon=16`) rendered on `PaintCx`.
//! Installed via `uicraft add range-slider`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn range_slider_part(
    slider: &RangeSlider,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (lo, hi) = slider.fractions();
    let lo = lo.clamp(0.0, 1.0);
    let hi = hi.clamp(lo, 1.0);
    let t = *tokens;

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .render_slot(move |cx, r, _| {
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

            let x_lo = track.x + track.width * lo;
            let x_hi = track.x + track.width * hi;
            if x_hi > x_lo {
                cx.fill_rounded_rect(
                    Rect {
                        x: x_lo,
                        y: track.y,
                        width: x_hi - x_lo,
                        height: track.height,
                    },
                    3.0,
                    t.fg_muted,
                );
            }

            let thumb_sz = t.icon_size as f64;
            let thumb_y = r.y + (r.height - thumb_sz) * 0.5;
            for tx in [x_lo, x_hi] {
                let tr = Rect {
                    x: tx - thumb_sz * 0.5,
                    y: thumb_y,
                    width: thumb_sz,
                    height: thumb_sz,
                };
                cx.fill_rounded_rect(tr, (thumb_sz * 0.5) as f32, t.surface_elevated);
                cx.stroke_rounded_rect(tr, (thumb_sz * 0.5) as f32, 1.0, t.border_active);
            }
        })
}
