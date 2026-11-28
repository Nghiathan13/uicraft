//! Neutral DatePicker recipe — trigger button (`h=32 · font=12 · r=8`) + calendar popup.
//! Installed via `uicraft add date-picker`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn date_picker_trigger_part(
    picker: &DatePicker,
    trigger_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let val = picker.formatted_value();
    let label = if val.is_empty() {
        placeholder.to_string()
    } else {
        val
    };
    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::OPEN, picker.is_open()))
        .text(label)
        .style(tokens.interactive_style().when(
            PartStateFlags::OPEN,
            BoxStyle::new()
                .bg(tokens.surface_active)
                .border(1.0, tokens.ring),
        ))
}
