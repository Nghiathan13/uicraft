//! Neutral ColorPicker recipe — live color swatch + HEX readout (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add color-picker`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn color_swatch_part(
    picker: &ColorPicker,
    id: NodeId,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let (r, g, b) = picker.rgb8();
    let hex = picker.hex();
    let t = *tokens;
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .style(tokens.interactive_style())
        .render_slot(move |cx, rect, _| {
            let sw = t.icon_size as f64;
            let sx = rect.x + t.pad_x as f64;
            let sy = rect.y + (rect.height - sw) * 0.5;
            cx.fill_rounded_rect(
                Rect {
                    x: sx,
                    y: sy,
                    width: sw,
                    height: sw,
                },
                4.0,
                Color::from_rgb8(r, g, b),
            );
            cx.stroke_rounded_rect(
                Rect {
                    x: sx,
                    y: sy,
                    width: sw,
                    height: sw,
                },
                4.0,
                1.0,
                t.border_strong,
            );
            let tx = sx + sw + t.gap as f64;
            let lh = t.line_height as f64;
            cx.draw_text_left(
                Rect {
                    x: tx,
                    y: rect.y + (rect.height - lh) * 0.5,
                    width: (rect.x + rect.width - tx - t.pad_x as f64).max(0.0),
                    height: lh,
                },
                &hex,
                t.control_text(t.fg),
            );
        })
}
