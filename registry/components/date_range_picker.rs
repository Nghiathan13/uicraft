//! Neutral DateRangePicker recipe — trigger (`h=32 · font=12 · r=8`) + range display.
//! Installed via `uicraft add date-range-picker`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn date_range_trigger_part(
    picker: &DateRangePicker,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = match picker.selected_range() {
        Some((s, e)) => format!(
            "{:04}-{:02}-{:02} → {:04}-{:02}-{:02}",
            s.year, s.month, s.day, e.year, e.month, e.day
        ),
        None => placeholder.to_string(),
    };
    PartSpec::new(picker.trigger_id())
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
