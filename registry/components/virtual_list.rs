//! Neutral VirtualList recipe — O(log N) Fenwick variable-height rows (`font=12 · r=8`).
//! Installed via `uicraft add virtual-list`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn virtual_list_row_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        )
}

pub fn virtual_list_row_part(
    list: &VirtualList,
    item: &VirtualListVisibleItem,
    id: NodeId,
    label: impl Into<String>,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = list.selected_index() == Some(item.index);
    let label_str = label.into();
    PartSpec::new(id)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::SELECTED, selected))
        .text(label_str.clone())
        .semantics(SemanticsNode::new(id, Role::ListboxOption, label_str).with_selected(selected))
        .style(virtual_list_row_style(tokens))
}
