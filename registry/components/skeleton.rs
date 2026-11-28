//! Neutral Skeleton loading placeholder recipe (`r=8` block / `r=999` circle, 0 hardcoded RGBs).
//! Drive `pulse` (`0.0..=1.0`) from a smooth `Tween` or frame clock for subtle shimmer modulation.
//! Installed via `uicraft add skeleton`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let f = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * f).round() as u8 };
    Color::from_rgba8(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

pub fn skeleton_style(pulse: f32, radius: f32, tokens: &GeistTokens) -> Style {
    let fill = lerp_color(tokens.surface_elevated, tokens.surface_hover, pulse);
    Style::new().base(BoxStyle::new().bg(fill).radius(radius))
}

pub fn skeleton_part(
    id: NodeId,
    width: f32,
    height: f32,
    pulse: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(height),
            },
            ..Default::default()
        })
        .style(skeleton_style(pulse, tokens.radius_ctrl, tokens))
}

pub fn skeleton_circle_part(
    id: NodeId,
    diameter: f32,
    pulse: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(diameter),
                height: taffy::Dimension::length(diameter),
            },
            ..Default::default()
        })
        .style(skeleton_style(pulse, 999.0, tokens))
}

/// Multi-line text skeleton block where the last line naturally shortens to 65% width.
pub fn skeleton_text_lines_part(
    id: NodeId,
    width: f32,
    lines: usize,
    pulse: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let count = lines.max(1);
    let line_h = (tokens.font_size).max(10.0);
    let gap = tokens.gap;
    let total_h = count as f32 * line_h + count.saturating_sub(1) as f32 * gap;
    let fill = lerp_color(tokens.surface_elevated, tokens.surface_hover, pulse);
    let radius = (line_h * 0.4).min(6.0);

    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(total_h),
            },
            ..Default::default()
        })
        .render_slot(move |cx, rect, _| {
            for i in 0..count {
                let frac = if count > 1 && i + 1 == count { 0.65 } else { 1.0 };
                let y = rect.y + i as f64 * (line_h + gap) as f64;
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x,
                        y,
                        width: rect.width * frac,
                        height: line_h as f64,
                    },
                    radius,
                    fill,
                );
            }
        })
}
