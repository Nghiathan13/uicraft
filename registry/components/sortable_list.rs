//! Neutral SortableList recipe — draggable list items (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add sortable-list`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn sortable_item_part(
    list: &SortableList,
    item: &SortableItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = list.active_item() == Some(item.id);
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, active))
        .text(format!("⋮⋮ {}", item.label))
        .semantics(SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone()))
        .style(tokens.interactive_style())
}
