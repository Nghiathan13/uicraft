//! Neutral Avatar recipe — `32x32` circular initials / image fallback (`font=12 · r=999`).
//! Installed via `uicraft add avatar`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn avatar_part(avatar: &Avatar, tokens: &GeistTokens) -> PartSpec {
    PartSpec::new(avatar.id())
        .layout(tokens.icon_control_layout())
        .text(avatar.initials())
        .semantics(avatar.semantics_node(Rect::default()))
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(999.0)
                .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg)),
        ))
}
