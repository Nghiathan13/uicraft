//! Neutral Checkbox recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8 · icon=16 · gap=8`.
//! Installed via `uicraft add checkbox`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn checkbox_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style().when(
        PartStateFlags::CHECKED,
        BoxStyle::new()
            .bg(tokens.surface_active)
            .border(1.0, tokens.border_active),
    )
}

pub fn checkbox_part(
    checkbox: &Checkbox,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let mark = match checkbox.state() {
        CheckedState::Checked => "[x]",
        CheckedState::Indeterminate => "[-]",
        CheckedState::Unchecked => "[ ]",
    };
    PartSpec::new(checkbox.id())
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::CHECKED, checkbox.is_checked())
                .with_flag(PartStateFlags::PRESSED, checkbox.is_pressed())
                .with_flag(PartStateFlags::DISABLED, checkbox.is_disabled()),
        )
        .text(format!("{mark} {label}"))
        .semantics(checkbox.semantics_node(label, Rect::default()))
        .style(checkbox_style(tokens))
}
