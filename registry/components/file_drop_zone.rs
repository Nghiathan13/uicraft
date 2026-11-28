//! Neutral FileDropZone recipe — drag-and-drop file region (`r=12 · font=12`).
//! Installed via `uicraft add file-drop-zone`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn file_drop_zone_part(
    zone: &FileDropZone,
    zone_id: NodeId,
    prompt: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let over = zone.is_drag_over();
    let label = if zone.accepted().is_empty() {
        prompt.to_string()
    } else {
        format!("{} file(s) attached", zone.accepted().len())
    };
    PartSpec::new(zone_id)
        .layout(layout)
        .interactive(true)
        .state(PartState::new().with_flag(PartStateFlags::HOVER, over))
        .text(label)
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(tokens.surface)
                        .border(1.0, tokens.border)
                        .radius(tokens.radius_card)
                        .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
                )
                .when(
                    PartStateFlags::HOVER,
                    BoxStyle::new()
                        .bg(tokens.surface_hover)
                        .border(1.0, tokens.ring)
                        .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::FOCUS_VISIBLE,
                    BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
