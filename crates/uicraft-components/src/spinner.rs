//! Geist circular loading indicator. Render a fixed phase when motion is reduced.
//! Installed via `uicraft add spinner`.

use std::f32::consts::TAU;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

fn arc_path(
    cx: f32,
    cy: f32,
    radius: f32,
    start_angle: f32,
    sweep: f32,
    steps: usize,
) -> VectorPath {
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
    spinner_visual_part(id, size, phase_turns, tokens).semantics(
        SemanticsNode::new(id, Role::Status, aria_label)
            .with_live(LiveRegion::Polite)
            .with_live_atomic(true),
    )
}

/// Use with a separate visible status message. Update `PartState::progress`
/// to change the phase in-place without rebuilding layout or status semantics.
pub fn spinner_visual_part(
    id: NodeId,
    size: f32,
    phase_turns: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let dim = if size.is_finite() {
        size.max(12.0)
    } else {
        tokens.icon_size.max(12.0)
    };
    let border = tokens.border;
    let fg = tokens.fg;
    let custom = tokens.part("spinner");

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(dim),
                height: taffy::Dimension::length(dim),
            },
            ..Default::default()
        })
        .state(PartState::new().with_progress(phase_turns))
        .render_slot(move |cx, rect, state| {
            let side = rect.width.min(rect.height) as f32;
            let stroke_w = (side * 0.125).clamp(1.5, 3.0);
            let r = ((side - stroke_w) * 0.5).max(2.0);
            let center_x = rect.x as f32 + rect.width as f32 * 0.5;
            let center_y = rect.y as f32 + rect.height as f32 * 0.5;
            let style = custom.as_ref().map(|style| style.resolve(state));
            let track_color = style.and_then(|style| style.border_color).unwrap_or(border);
            let fill_color = style
                .and_then(|style| style.text_color)
                .map_or(fg, |(r, g, b)| Color::from_rgb8(r, g, b));
            let phase = if state.progress.is_finite() {
                state.progress.rem_euclid(1.0)
            } else {
                0.0
            };

            let track = arc_path(center_x, center_y, r, 0.0, TAU, 28);
            cx.stroke_path(
                track,
                StrokeStyle::new(stroke_w).with_cap(LineCap::Round),
                track_color,
            );

            let start = phase * TAU - TAU * 0.25;
            let arc = arc_path(center_x, center_y, r, start, TAU * 0.28, 16);
            cx.stroke_path(
                arc,
                StrokeStyle::new(stroke_w).with_cap(LineCap::Round),
                fill_color,
            );
        })
}
