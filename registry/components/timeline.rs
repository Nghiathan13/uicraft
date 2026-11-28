//! Neutral Timeline recipe — ordered activity / milestone rows (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add timeline`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn timeline_item_part(
    item: &TimelineItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let dot = match item.status {
        TimelineStatus::Completed => "●",
        TimelineStatus::Active => "◉",
        TimelineStatus::Pending => "○",
        TimelineStatus::Error => "!",
    };
    let text = match &item.timestamp {
        Some(ts) => format!("{dot} {}  ·  {ts}", item.title),
        None => format!("{dot} {}", item.title),
    };
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(true)
        .text(text)
        .semantics(SemanticsNode::new(item.id, Role::Label, item.title.clone()))
        .style(tokens.interactive_style())
}
