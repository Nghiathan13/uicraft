//! Neutral RadioGroup recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add radio-group`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn radio_item_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style().when(
        PartStateFlags::SELECTED,
        BoxStyle::new()
            .bg(tokens.surface_active)
            .border(1.0, tokens.border_active)
            .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
    )
}

pub fn radio_item_part(
    group: &RadioGroup,
    id: NodeId,
    label: &'static str,
    disabled: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = group.is_selected(id);
    let glyph = if selected { "(o)" } else { "( )" };
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(format!("{glyph} {label}"))
        .semantics(
            SemanticsNode::new(id, Role::Radio, label)
                .with_checked(if selected {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                })
                .with_disabled(disabled),
        )
        .style(radio_item_style(tokens))
}
