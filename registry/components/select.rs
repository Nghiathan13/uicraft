//! Neutral Select recipe — `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add select`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn select_trigger_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style().when(
        PartStateFlags::OPEN,
        BoxStyle::new()
            .bg(tokens.surface_active)
            .border(1.0, tokens.ring),
    )
}

pub fn select_option_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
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
