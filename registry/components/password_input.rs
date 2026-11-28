//! Neutral PasswordInput recipe — `h=32 · font=12 · r=8`, auto-redacted `.with_secret()`.
//! Installed via `uicraft add password-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn password_input_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().border(1.0, tokens.border_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new()
                .border(1.0, tokens.ring)
                .focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn password_input_part(
    pw: &PasswordInput,
    input_id: NodeId,
    aria_label: &'static str,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let display = if pw.value().is_empty() {
        placeholder.to_string()
    } else {
        pw.display_text()
    };

    PartSpec::new(input_id)
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .text(display)
        .semantics(pw.semantics_node(aria_label, Rect::default()))
        .style(password_input_style(tokens))
}
