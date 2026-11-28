//! Neutral Stepper recipe — multi-step wizard indicators (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add stepper`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn stepper_item_part(
    stepper: &Stepper,
    index: usize,
    step: &StepItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = stepper.active_index() == index;
    let badge = match step.status {
        StepStatus::Completed => "✓",
        StepStatus::Error => "!",
        _ => "",
    };
    let text = if badge.is_empty() {
        format!("{}. {}", index + 1, step.title)
    } else {
        format!("{badge} {}", step.title)
    };
    PartSpec::new(step.id)
        .layout(layout)
        .interactive(!step.disabled)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::DISABLED, step.disabled),
        )
        .text(text)
        .semantics(
            SemanticsNode::new(step.id, Role::Button, step.title.clone())
                .with_disabled(step.disabled),
        )
        .style(tokens.interactive_style().when(
            PartStateFlags::SELECTED,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.border_active)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        ))
}
