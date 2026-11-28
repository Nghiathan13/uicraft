//! Neutral TimeField recipe — segmented HH:MM:SS input (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add time-field`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn time_field_part(
    field: &TimeField,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(field.id())
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .text(field.formatted())
        .semantics(field.semantics_node(label, Rect::default()))
        .style(tokens.interactive_style())
}
