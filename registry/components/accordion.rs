//! Neutral Accordion recipe — expandable section header (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add accordion`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn accordion_trigger_part(
    accordion: &Accordion,
    trigger_id: NodeId,
    title: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let open = accordion.is_open(trigger_id);
    let glyph = if open { "▾" } else { "▸" };
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::OPEN, open))
        .text(format!("{glyph} {title}"))
        .semantics(SemanticsNode::new(trigger_id, Role::Button, title).with_expanded(open))
        .style(tokens.interactive_style())
}
