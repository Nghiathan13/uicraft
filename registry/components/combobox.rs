//! Neutral Combobox recipe — searchable input + option list (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add combobox`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn combobox_input_part(
    combo: &Combobox,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if combo.query().is_empty() {
        placeholder.to_string()
    } else {
        combo.query().to_string()
    };
    PartSpec::new(combo.input_id())
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .state(PartState::new().with_flag(PartStateFlags::OPEN, combo.is_open()))
        .text(text)
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(tokens.surface_elevated)
                        .border(1.0, tokens.border)
                        .radius(tokens.radius_ctrl)
                        .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::HOVER,
                    BoxStyle::new().border(1.0, tokens.border_hover),
                )
                .when(
                    PartStateFlags::FOCUSED,
                    BoxStyle::new()
                        .border(1.0, tokens.ring)
                        .focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}

pub fn combobox_option_part(
    combo: &Combobox,
    item: &ComboboxItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = combo.is_selected(item.id);
    let highlighted = combo.highlighted() == Some(item.id);
    PartSpec::new(item.id)
        .layout(layout)
        .interactive(true)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::HIGHLIGHTED, highlighted)
                .with_flag(PartStateFlags::SELECTED, selected),
        )
        .text(item.label.clone())
        .semantics(
            SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone())
                .with_selected(selected),
        )
        .style(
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
                    PartStateFlags::SELECTED,
                    BoxStyle::new()
                        .bg(tokens.surface_active)
                        .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
                ),
        )
}
