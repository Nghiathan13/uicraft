//! Neutral Listbox recipe — selectable list rows (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add listbox`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn listbox_option_part(
    listbox: &Listbox,
    id: NodeId,
    label: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = listbox.is_selected(id);
    let label_str = label.into();
    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, listbox.is_pressed(id)),
        )
        .text(label_str.clone())
        .semantics(SemanticsNode::new(id, Role::ListboxOption, label_str).with_selected(selected))
        .style(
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
                        .border(1.0, tokens.border_active)
                        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::FOCUS_VISIBLE,
                    BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
