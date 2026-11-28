//! Neutral Kbd shortcut keycap pill (`h=20 · font=11 · r=6`), 0 hardcoded colors.
//! Installed via `uicraft add kbd`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn kbd_part(id: NodeId, keys: impl Into<String>, width: f32, tokens: &GeistTokens) -> PartSpec {
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(20.0),
            },
            ..Default::default()
        })
        .text(keys.into())
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border_strong)
                .radius(6.0)
                .text(11.0, true, GeistTokens::rgb(tokens.fg_muted)),
        ))
}
