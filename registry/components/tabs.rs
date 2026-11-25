//! Geist Tabs recipe — segmented tab trigger styling wired to `Tabs` primitive.
//! Installed via `uicraft add tabs`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tab_trigger_style(tokens: &GeistTokens) -> Style {
    Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text(13.0, false, GeistTokens::rgb(tokens.fg_muted)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(tokens.surface_hover)
                .text(13.0, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border_strong)
                .text(13.0, true, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
        )
}

pub fn tab_trigger_part(
    tabs: &Tabs,
    id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = tabs.is_selected(id);
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, tabs.is_pressed(id)),
        )
        .text(label)
        .semantics(SemanticsNode::new(id, Role::Tab, label).with_selected(selected))
        .style(tab_trigger_style(tokens))
}
