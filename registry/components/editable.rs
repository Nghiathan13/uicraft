//! Neutral Editable recipe — click-to-edit inline field (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add editable`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn editable_part(
    editable: &Editable,
    aria_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if editable.is_editing() {
        editable.draft().to_string()
    } else {
        editable.value().to_string()
    };

    let style = if editable.is_editing() {
        Style::new()
            .base(
                BoxStyle::new()
                    .bg(tokens.surface_elevated)
                    .border(1.0, tokens.ring)
                    .radius(tokens.radius_ctrl)
                    .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
            )
            .when(
                PartStateFlags::FOCUSED,
                BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
            )
    } else {
        tokens.interactive_style()
    };

    PartSpec::new(editable.id())
        .layout(layout)
        .interactive(true)
        .text_input(editable.is_editing())
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, editable.is_disabled()))
        .text(text)
        .semantics(editable.semantics_node(aria_label, Rect::default()))
        .style(style)
}
