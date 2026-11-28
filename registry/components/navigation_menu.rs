//! Neutral NavigationMenu recipe — horizontal nav triggers + viewport (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add navigation-menu`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn nav_trigger_part(
    menu: &NavigationMenu,
    index: usize,
    item: &NavMenuItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = menu.active_index() == Some(index);
    PartSpec::new(item.trigger_id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(PartStateFlags::DISABLED, item.disabled),
        )
        .text(item.label.clone())
        .semantics(
            SemanticsNode::new(item.trigger_id, Role::Button, item.label.clone())
                .with_expanded(open)
                .with_disabled(item.disabled),
        )
        .style(
            tokens.interactive_style().when(
                PartStateFlags::OPEN,
                BoxStyle::new()
                    .bg(tokens.surface_active)
                    .border(1.0, tokens.border_active),
            ),
        )
}
