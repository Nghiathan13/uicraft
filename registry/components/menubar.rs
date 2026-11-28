//! Neutral MenuBar recipe — horizontal desktop menu bar (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add menubar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn menubar_trigger_style(tokens: &GeistTokens) -> Style {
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
            PartStateFlags::OPEN,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn menubar_trigger_part(
    entry: &MenuBarEntry,
    is_open: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(entry.trigger_id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, is_open)
                .with_flag(PartStateFlags::DISABLED, entry.disabled),
        )
        .text(entry.label.clone())
        .semantics(
            SemanticsNode::new(entry.trigger_id, Role::MenuItem, entry.label.clone())
                .with_expanded(is_open)
                .with_disabled(entry.disabled),
        )
        .style(menubar_trigger_style(tokens))
}
