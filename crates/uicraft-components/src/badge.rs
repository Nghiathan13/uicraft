//! Neutral Badge recipe — compact pill (`font=12 · r=999`), 0 hardcoded tone colors.
//! Installed via `uicraft add badge`. Override `.style(tokens.themed_only("badge", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn badge_style(tokens: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(tokens.surface_elevated)
            .border(1.0, tokens.border)
            .radius(999.0)
            .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
    )
}

/// Natural pill size for a label. Measure using the same scale as the rendered text.
pub fn badge_size(label: &str, tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> Size {
    let text = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted));
    let scale = scale.max(0.01);
    let metrics = engine.measure_text_aligned(label, text, TextAlign::Center, None, scale);
    let scale = f64::from(scale);
    let width = (f64::from(metrics.width) * scale).ceil() / scale;
    Size {
        width: (width + 2.0 * f64::from(tokens.pad_x)).ceil(),
        height: f64::from(metrics.height.max(tokens.line_height) + tokens.pad_y).ceil(),
    }
}

pub fn badge_part(
    id: NodeId,
    label: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = label.into();
    PartSpec::new(id)
        .layout(layout)
        .text(label.clone())
        .semantics(SemanticsNode::new(id, Role::Label, label))
        .style(badge_style(tokens))
}
