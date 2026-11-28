//! Neutral Alert / Callout banner recipe (`font=12 · lh=16 · pad=8x12 · r=8`).
//! Installed via `uicraft add alert`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn alert_part(
    id: NodeId,
    message: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let msg = message.into();
    PartSpec::new(id)
        .layout(layout)
        .text(msg.clone())
        .semantics(SemanticsNode::new(id, Role::Alert, msg).with_live(LiveRegion::Polite))
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        ))
}
