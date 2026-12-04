//! Decorative Geist loading placeholders. Use a fixed pulse of zero for a static placeholder.
//! Reserve the eventual content bounds and provide the loading status separately.
//! Customize the placeholder fill in `[parts.skeleton]`.
//! Installed via `uicraft add skeleton`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

fn skeleton_fill(pulse: f32, tokens: &GeistTokens) -> Color {
    let f = if pulse.is_finite() {
        pulse.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a = tokens.border_strong;
    let b = tokens.surface_hover;
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * f).round() as u8 };
    Color::from_rgba8(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

fn skeleton_box_style(pulse: f32, radius: f32, tokens: &GeistTokens) -> BoxStyle {
    let background = tokens
        .part("skeleton")
        .and_then(|style| style.resolve(&PartState::new()).background)
        .unwrap_or_else(|| Background::Solid(skeleton_fill(pulse, tokens)));
    BoxStyle {
        background: Some(background),
        ..BoxStyle::new().radius(radius)
    }
}

pub fn skeleton_style(pulse: f32, radius: f32, tokens: &GeistTokens) -> Style {
    Style::new().base(skeleton_box_style(pulse, radius, tokens))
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
    let radius = (line_h * 0.4).min(6.0);
    let style = skeleton_box_style(pulse, radius, tokens);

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
                let frac = if count > 1 && i + 1 == count {
                    0.65
                } else {
                    1.0
                };
                let y = rect.y + i as f64 * (line_h + gap) as f64;
                style.paint(
                    cx,
                    Rect {
                        x: rect.x,
                        y,
                        width: rect.width * frac,
                        height: line_h as f64,
                    },
                    None,
                );
            }
        })
}
