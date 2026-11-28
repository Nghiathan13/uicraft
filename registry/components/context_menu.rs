//! Neutral ContextMenu recipe — right-click popup surface + items (`row_h=32 · font=12 · r=8`).
//! Installed via `uicraft add context-menu`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn context_menu_item_style(tokens: &GeistTokens) -> Style {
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
            PartStateFlags::DISABLED,
            BoxStyle::new().text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_disabled)),
        )
}

pub fn context_menu_item_part(
    item: &MenuItem,
    highlighted: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let prefix = match item.is_checked() {
        Some(true) => "✓ ",
        Some(false) => "  ",
        None => "",
    };
    PartSpec::new(item.id)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::HOVER, highlighted)
                .with_flag(PartStateFlags::DISABLED, item.disabled),
        )
        .text(format!("{prefix}{}", item.label))
        .semantics(
            SemanticsNode::new(item.id, Role::MenuItem, item.label.clone())
                .with_disabled(item.disabled),
        )
        .style(context_menu_item_style(tokens))
}
