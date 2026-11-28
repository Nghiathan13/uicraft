//! Neutral Dropdown recipe — trigger (`h=32 · font=12 · r=8`) + floating menu items.
//! Installed via `uicraft add dropdown`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn dropdown_trigger_part(
    dropdown: &Dropdown,
    trigger_id: NodeId,
    label: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, dropdown.is_open())
                .with_flag(PartStateFlags::PRESSED, dropdown.is_trigger_pressed()),
        )
        .text(format!("{label} ▾"))
        .style(tokens.interactive_style().when(
            PartStateFlags::OPEN,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active),
        ))
}

pub fn dropdown_item_style(tokens: &GeistTokens) -> Style {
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
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        )
}
