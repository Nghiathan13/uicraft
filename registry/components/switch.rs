//! Geist Switch recipe — accessible toggle with `CHECKED` and `FOCUS_VISIBLE` styling.
//! Installed via `uicraft add switch`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn switch_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border_strong)
                .radius(tokens.radius_ctrl)
                .text(13.0, true, GeistTokens::rgb(tokens.fg_muted)),
        )
        .when(
            PartStateFlags::CHECKED,
            BoxStyle::new()
                .bg(tokens.success)
                .border(1.0, tokens.success)
                .text(13.0, true, (9, 9, 11)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn switch_part(
    switch: &Switch,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if switch.is_on() {
        format!("[ON] {label}")
    } else {
        format!("[OFF] {label}")
    };
    PartSpec::new(switch.id())
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::CHECKED, switch.is_on()))
        .text(text)
        .semantics(switch.semantics_node(label, Rect::default()))
        .style(switch_style(tokens))
}
