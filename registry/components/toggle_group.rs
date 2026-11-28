//! Neutral ToggleGroup recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add toggle-group`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn toggle_group_item_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style().when(
        PartStateFlags::SELECTED,
        BoxStyle::new()
            .bg(tokens.surface_active)
            .border(1.0, tokens.border_active)
            .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
    )
}

pub fn toggle_group_item_part(
    group: &ToggleGroup,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = group.is_pressed(id);
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::SELECTED, active))
        .text(label)
        .semantics(SemanticsNode::new(id, Role::Button, label).with_pressed(if active {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        }))
        .style(toggle_group_item_style(tokens))
}
