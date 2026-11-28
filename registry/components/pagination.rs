//! Neutral Pagination recipe — `32x32` page buttons (`font=12 · r=8`).
//! Installed via `uicraft add pagination`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn pagination_button_part(
    id: NodeId,
    label: impl Into<String>,
    selected: bool,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let label_str = label.into();
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(!disabled)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label_str.clone())
        .semantics(
            SemanticsNode::new(id, Role::Button, label_str)
                .with_selected(selected)
                .with_disabled(disabled),
        )
        .style(tokens.interactive_style().when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        ))
}
