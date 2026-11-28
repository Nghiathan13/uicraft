//! Neutral Meter gauge recipe — hairline track + proportional fill (`r=4`).
//! Installed via `uicraft add meter`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn meter_part(
    meter: &Meter,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let frac = meter.fraction().clamp(0.0, 1.0);
    let t = *tokens;
    PartSpec::new(meter.id())
        .layout(layout)
        .semantics(meter.semantics_node(label, Rect::default()))
        .render_slot(move |cx, r, _| {
            let rad = (r.height * 0.5).min(4.0) as f32;
            cx.fill_rounded_rect(r, rad, t.surface_elevated);
            cx.stroke_rounded_rect(r, rad, 1.0, t.border);
            let fw = (r.width * frac).max(0.0);
            if fw > 0.5 {
                cx.fill_rounded_rect(Rect { width: fw, ..r }, rad, t.fg_muted);
            }
        })
}
