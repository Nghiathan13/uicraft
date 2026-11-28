//! Neutral Circular Spinner recipe — vector arc indicator (`16px` default, `LineCap::Round`).
//! Drive `phase_turns` (`0.0..1.0`) from an animation timer or `Timestamp` for smooth 60/120fps spin.
//! Installed via `uicraft add spinner`. Override `.style(...)` freely whenever needed.

use std::f32::consts::TAU;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

fn arc_path(cx: f32, cy: f32, radius: f32, start_angle: f32, sweep: f32, steps: usize) -> VectorPath {
    let mut b = VectorPath::builder();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let angle = start_angle + sweep * t;
        let x = cx + radius * angle.cos();
        let y = cy + radius * angle.sin();
        if i == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.build()
}

pub fn spinner_part(
    id: NodeId,
    size: f32,
    phase_turns: f32,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let t = *tokens;
    let dim = size.max(12.0);
    let phase = phase_turns.rem_euclid(1.0);

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(dim),
                height: taffy::Dimension::length(dim),
            },
            ..Default::default()
        })
        .semantics(SemanticsNode::new(id, Role::Status, aria_label).with_live(LiveRegion::Polite))
        .render_slot(move |cx, rect, _| {
            let side = rect.width.min(rect.height) as f32;
            let stroke_w = (side * 0.125).clamp(1.5, 3.0);
            let r = ((side - stroke_w) * 0.5).max(2.0);
            let center_x = rect.x as f32 + rect.width as f32 * 0.5;
            let center_y = rect.y as f32 + rect.height as f32 * 0.5;

            let track = arc_path(center_x, center_y, r, 0.0, TAU, 28);
            cx.stroke_path(
                track,
                StrokeStyle::new(stroke_w).with_cap(LineCap::Round),
                t.border,
            );

            let start = phase * TAU - TAU * 0.25;
            let arc = arc_path(center_x, center_y, r, start, TAU * 0.28, 16);
            cx.stroke_path(
                arc,
                StrokeStyle::new(stroke_w).with_cap(LineCap::Round),
                t.fg,
            );
        })
}
