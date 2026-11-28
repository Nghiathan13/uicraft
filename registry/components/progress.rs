//! Neutral Progress bar recipe — hairline track + proportional fill (`r=4`).
//! Installed via `uicraft add progress`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn progress_part(
    progress: &Progress,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let frac = progress.fraction().unwrap_or(0.35).clamp(0.0, 1.0);
    let t = *tokens;
    PartSpec::new(progress.id())
        .layout(layout)
        .semantics(progress.semantics_node(label, Rect::default()))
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
