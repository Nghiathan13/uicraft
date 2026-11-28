//! Neutral Toolbar recipe — roving-focus action buttons (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add toolbar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn toolbar_button_part(
    toolbar: &Toolbar,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, toolbar.is_pressed(id)))
        .text(label)
        .semantics(SemanticsNode::new(id, Role::Button, label))
        .style(tokens.interactive_style())
}
