//! Neutral Breadcrumb recipe — hierarchical path links (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add breadcrumb`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn breadcrumb_item_part(
    item: &BreadcrumbItem,
    is_current: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let fg = if is_current {
        tokens.fg
    } else {
        tokens.fg_muted
    };
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(!is_current && !item.disabled)
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, item.disabled))
        .text(item.label.clone())
        .semantics(
            SemanticsNode::new(item.id, Role::Link, item.label.clone()).with_disabled(item.disabled),
        )
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(Color::TRANSPARENT)
                        .radius(tokens.radius_ctrl)
                        .text(tokens.font_size, is_current, GeistTokens::rgb(fg)),
                )
                .when(
                    PartStateFlags::HOVER,
                    BoxStyle::new()
                        .bg(tokens.surface_hover)
                        .text(tokens.font_size, is_current, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::PRESSED,
                    BoxStyle::new().bg(tokens.surface_active),
                )
                .when(
                    PartStateFlags::FOCUS_VISIBLE,
                    BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
