//! Neutral Switch recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add switch`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn switch_style(tokens: &GeistTokens) -> Style {
    tokens
        .interactive_style()
        .when(
            PartStateFlags::CHECKED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        )
}

pub fn switch_part(
    switch: &Switch,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if switch.is_on() {
        format!("[ON] {label}")
    } else {
        format!("[OFF] {label}")
    };
    PartSpec::new(switch.id())
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::CHECKED, switch.is_on()))
        .text(text)
        .semantics(switch.semantics_node(label, Rect::default()))
        .style(switch_style(tokens))
}
