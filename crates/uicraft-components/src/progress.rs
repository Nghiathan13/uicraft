//! Neutral Progress bar recipe — hairline track + proportional fill (`r=4`).
//! Installed via `uicraft add progress`. Override `.style(tokens.themed_only("progress", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn progress_part(
    progress: &Progress,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let fraction = progress.fraction();
    let fill = tokens.fg;
    let track = tokens.themed_only(
        "progress",
        Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(4.0),
        ),
    );
    PartSpec::new(progress.id())
        .layout(layout)
        .semantics(progress.semantics_node(label, Rect::default()))
        .style(track)
        .render_slot(move |cx, r, _| {
            let rad = (r.height * 0.5).min(4.0) as f32;
            let width = r.width * fraction.unwrap_or(0.28);
            let x = if fraction.is_some() {
                r.x
            } else {
                r.x + (r.width - width) * 0.5
            };
            if width > 0.5 && r.height > 0.0 {
                cx.fill_rounded_rect(Rect { x, width, ..r }, rad, fill);
            }
        })
}
