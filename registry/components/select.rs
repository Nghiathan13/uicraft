//! Geist Select recipe — combobox trigger & floating option menu styling.
//! Installed via `uicraft add select`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn select_trigger_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border_strong)
                .radius(tokens.radius_ctrl)
                .text(14.0, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().border(1.0, tokens.ring),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn select_option_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(6.0)
                .text(13.0, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text(13.0, true, GeistTokens::rgb(tokens.fg)),
        )
}

pub fn select_trigger_part(
    select: &Select,
    trigger_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = select
        .selected_option()
        .map(|o| format!("{} ▾", o.label))
        .unwrap_or_else(|| format!("{placeholder} ▾"));

    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::OPEN, select.is_open()))
        .text(label)
        .style(select_trigger_style(tokens))
}
