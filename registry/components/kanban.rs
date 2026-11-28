//! Neutral KanbanBoard recipe — column surface (`r=12`) + draggable cards (`font=12 · r=8`).
//! Installed via `uicraft add kanban`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn kanban_column_part(
    col: &KanbanColumn,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(col.node_id)
        .layout(layout)
        .text(col.title.clone())
        .semantics(SemanticsNode::new(col.node_id, Role::Region, col.title.clone()))
        .style(tokens.surface_style())
}

pub fn kanban_card_part(
    card: &KanbanCard,
    dragging: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(card.id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, dragging))
        .text(card.title.clone())
        .semantics(SemanticsNode::new(card.id, Role::Button, card.title.clone()))
        .style(tokens.interactive_style())
}
