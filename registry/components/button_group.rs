//! Neutral ButtonGroup recipe — seamless joined button strip (`h=32 · font=12 · r=8`).
//! Outer container provides the rounded hairline frame while inner buttons share clean 1px seams.
//! Installed via `uicraft add button-group`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonGroupPosition {
    Only,
    First,
    Middle,
    Last,
}

pub fn button_group_container_part(
    id: NodeId,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_row(0.0);
    layout.size.height = taffy::Dimension::length(tokens.ctrl_height);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Group, aria_label))
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl),
        ))
}

pub fn button_group_item_part(
    button: &Button,
    label: &'static str,
    position: ButtonGroupPosition,
    active: bool,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let radius = match position {
        ButtonGroupPosition::Only => tokens.radius_ctrl,
        ButtonGroupPosition::First | ButtonGroupPosition::Last => (tokens.radius_ctrl - 1.0).max(0.0),
        ButtonGroupPosition::Middle => 0.0,
    };
    let show_left_divider = matches!(
        position,
        ButtonGroupPosition::Middle | ButtonGroupPosition::Last
    );
    let t = *tokens;

    let style = Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .radius(radius)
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
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(tokens.surface_disabled)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_disabled)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 1.0, tokens.ring),
        );

    PartSpec::new(button.id())
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length((tokens.ctrl_height - 2.0).max(20.0)),
            },
            ..Default::default()
        })
        .interactive(!button.is_disabled())
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, button.is_pressed())
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::DISABLED, button.is_disabled()),
        )
        .text(label)
        .semantics(button.semantics_node(label, Rect::default()))
        .style(style)
        .render_slot(move |cx, rect, _| {
            if show_left_divider {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x,
                        y: rect.y + 4.0,
                        width: 1.0,
                        height: (rect.height - 8.0).max(0.0),
                    },
                    0.0,
                    t.border,
                );
            }
        })
}
