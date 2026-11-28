//! Neutral NumberInput recipe — spin input + step buttons (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add number-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn number_input_field_part(
    num: &NumberInput,
    input_id: NodeId,
    aria_label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(input_id)
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .text(num.text().to_string())
        .semantics(
            SemanticsNode::new(input_id, Role::SpinButton, aria_label)
                .with_text_value(num.text().to_string()),
        )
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

pub fn number_step_button_part(
    id: NodeId,
    symbol: &'static str,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(id)
        .layout(tokens.icon_control_layout())
        .interactive(true)
        .text(symbol)
        .semantics(SemanticsNode::new(id, Role::Button, aria_label))
        .style(tokens.interactive_style())
}
