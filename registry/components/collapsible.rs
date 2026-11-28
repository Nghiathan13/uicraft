//! Neutral Collapsible recipe — disclosure toggle (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add collapsible`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn collapsible_trigger_part(
    collapsible: &Collapsible,
    trigger_id: NodeId,
    title: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = collapsible.is_open();
    let glyph = if open { "▾" } else { "▸" };
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::OPEN, open))
        .text(format!("{glyph} {title}"))
        .semantics(SemanticsNode::new(trigger_id, Role::Button, title).with_expanded(open))
        .style(tokens.interactive_style())
}
