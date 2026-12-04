//! Neutral Meter gauge recipe — hairline track + proportional fill (`r=4`).
//! Installed via `uicraft add meter`. Override `.style(tokens.themed_only("meter", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn meter_part(
    meter: &Meter,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let fraction = meter.fraction();
    let [low, high] = meter.threshold_fractions();
    let thresholds = [low, high.filter(|high| Some(*high) != low)];
    let fill = tokens.fg;
    let track = tokens.surface_elevated;
    let style = tokens.themed_only(
        "meter",
        Style::new().base(
            BoxStyle::new()
                .bg(track)
                .border(1.0, tokens.border)
                .radius(4.0),
        ),
    );
    PartSpec::new(meter.id())
        .layout(layout)
        .semantics(meter.semantics_node(label, Rect::default()))
        .style(style)
        .render_slot(move |cx, r, _| {
            let rad = (r.height * 0.5).min(4.0) as f32;
            let width = r.width * fraction;
            if width > 0.5 && r.height > 0.0 {
                cx.fill_rounded_rect(Rect { width, ..r }, rad, fill);
            }
            for threshold in thresholds.into_iter().flatten() {
                let x = r.width * threshold;
                if x >= 2.0 && x <= r.width - 2.0 && r.height > 2.0 {
                    let color = if threshold <= fraction { track } else { fill };
                    cx.fill_rounded_rect(
                        Rect {
                            x: r.x + x - 0.5,
                            width: 1.0,
                            ..r
                        },
                        0.0,
                        color,
                    );
                }
            }
        })
}
