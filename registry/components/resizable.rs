//! Neutral Resizable recipe — subtle hairline split-pane handle (`Hover -> Pressed`).
//! Installed via `uicraft add resizable`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn resizable_handle_part(
    resizable: &Resizable,
    handle_id: NodeId,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(handle_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::PRESSED, resizable.is_dragging()))
        .semantics(resizable.semantics_node(label, Rect::default()))
        .style(
            Style::new()
                .base(BoxStyle::new().bg(tokens.border).radius(2.0))
                .when(
                    PartStateFlags::HOVER,
                    BoxStyle::new().bg(tokens.border_hover),
                )
                .when(
                    PartStateFlags::PRESSED,
                    BoxStyle::new().bg(tokens.border_active),
                )
                .when(
                    PartStateFlags::FOCUS_VISIBLE,
                    BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
