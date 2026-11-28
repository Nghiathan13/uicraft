//! Neutral Tree recipe — expandable hierarchy rows (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add tree`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tree_row_part(
    tree: &Tree,
    id: NodeId,
    label: &str,
    depth: usize,
    has_children: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let expanded = tree.is_expanded(id);
    let selected = tree.is_selected(id);
    let indent = "  ".repeat(depth);
    let chevron = if !has_children {
        "·"
    } else if expanded {
        "▾"
    } else {
        "▸"
    };
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::OPEN, expanded),
        )
        .text(format!("{indent}{chevron} {label}"))
        .semantics(
            SemanticsNode::new(id, Role::TreeItem, label.to_string())
                .with_selected(selected)
                .with_expanded(expanded),
        )
        .style(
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
                    PartStateFlags::SELECTED,
                    BoxStyle::new()
                        .bg(tokens.surface_active)
                        .border(1.0, tokens.border_active),
                ),
        )
}
