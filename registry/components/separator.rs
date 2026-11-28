//! Neutral Separator recipe — 1px horizontal or vertical hairline divider.
//! Installed via `uicraft add separator`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn separator_part(sep: &Separator, length: f32, tokens: &GeistTokens) -> PartSpec {
    let (w, h) = match sep.orientation() {
        Orientation::Horizontal => (length, 1.0),
        Orientation::Vertical => (1.0, length),
    };
    let mut spec = PartSpec::new(sep.id())
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(w),
                height: taffy::Dimension::length(h),
            },
            ..Default::default()
        })
        .style(Style::new().base(BoxStyle::new().bg(tokens.border)));
    if let Some(sem) = sep.semantics_node("Separator", Rect::default()) {
        spec = spec.semantics(sem);
    }
    spec
}
