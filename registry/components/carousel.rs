//! Neutral Carousel recipe — prev/next `32x32` buttons + indicator dots (`font=12 · r=8`).
//! Installed via `uicraft add carousel`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn carousel_nav_button_part(
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(!disabled)
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .text(symbol)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label).with_disabled(disabled))
        .style(tokens.interactive_style())
}

pub fn carousel_dot_part(
    id: NodeId,
    active: bool,
    index: usize,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(if active { 20.0 } else { 8.0 }),
                height: taffy::Dimension::length(8.0),
            },
            ..Default::default()
        })
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::SELECTED, active))
        .semantics(
            SemanticsNode::new(id, Role::Tab, format!("Slide {}", index + 1)).with_selected(active),
        )
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(if active {
                            tokens.fg
                        } else {
                            tokens.border_strong
                        })
                        .radius(4.0),
                )
                .when(PartStateFlags::HOVER, BoxStyle::new().bg(tokens.fg_muted)),
        )
}
