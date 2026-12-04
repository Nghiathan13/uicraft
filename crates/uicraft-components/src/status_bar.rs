//! Geist bottom-edge status bar (`h=24 · font=11 · gap=8`).
//! Use a message part for meaningful updates and ordinary items for routine information.
//! Installed via `uicraft add status-bar`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub const STATUS_BAR_HEIGHT: f32 = 24.0;

pub fn status_bar_container_part(
    id: NodeId,
    width: f32,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_row(tokens.gap);
    layout.size = taffy::Size {
        width: taffy::Dimension::length(width),
        height: taffy::Dimension::length(STATUS_BAR_HEIGHT),
    };
    layout.padding = taffy::Rect {
        left: taffy::LengthPercentage::length(tokens.pad_x),
        right: taffy::LengthPercentage::length(tokens.pad_x),
        top: taffy::LengthPercentage::length(0.0),
        bottom: taffy::LengthPercentage::length(0.0),
    };

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Group, aria_label))
        .style(
            tokens.themed_only(
                "status_bar",
                Style::new().base(
                    BoxStyle::new()
                        .bg(tokens.surface)
                        .border(1.0, tokens.border),
                ),
            ),
        )
}

pub fn status_bar_item_part(
    id: NodeId,
    label: impl Into<String>,
    width: f32,
    interactive: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = label.into();
    let font = (tokens.font_size - 1.0).max(10.0);
    let mut style = Style::new().base(
        BoxStyle::new()
            .radius(4.0)
            .text(font, false, GeistTokens::rgb(tokens.fg_muted))
            .text_overflow(TextOverflow::Ellipsis),
    );
    if interactive {
        style = style
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(tokens.surface_hover).text(
                    font,
                    false,
                    GeistTokens::rgb(tokens.fg),
                ),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(tokens.surface_pressed).text(
                    font,
                    false,
                    GeistTokens::rgb(tokens.fg),
                ),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 1.0, tokens.ring),
            );
    }

    let role = if interactive {
        Role::Button
    } else {
        Role::Label
    };
    let part = PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(STATUS_BAR_HEIGHT - 4.0),
            },
            ..Default::default()
        })
        .interactive(interactive)
        .text(text.clone())
        .semantics(SemanticsNode::new(id, role, text).with_focusable(interactive))
        .style(tokens.themed_only("status_bar_item", style));
    if interactive {
        part.cursor(CursorIcon::Pointer)
    } else {
        part
    }
}

/// A visible, polite announcement of a meaningful change. Keep the same ID
/// when its message changes so the surrounding status bar remains quiet.
pub fn status_bar_message_part(
    id: NodeId,
    message: impl Into<String>,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let message = message.into();
    status_bar_item_part(id, message.clone(), width, false, tokens).semantics(
        SemanticsNode::new(id, Role::Status, message)
            .with_live(LiveRegion::Polite)
            .with_live_atomic(true),
    )
}

pub fn status_bar_separator_part(id: NodeId, tokens: &GeistTokens) -> PartSpec {
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(1.0),
                height: taffy::Dimension::length(12.0),
            },
            ..Default::default()
        })
        .style(Style::new().base(BoxStyle::new().bg(tokens.border)))
}
