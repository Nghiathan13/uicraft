//! Neutral ScrollArea recipe — clipped viewport + slim neutral scrollbar thumb.
//! Installed via `uicraft add scroll-area`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn scrollbar_thumb_part(
    area: &ScrollArea,
    thumb_id: NodeId,
    viewport_rect: Rect,
    tokens: &GeistTokens,
) -> Option<(PartSpec, Rect)> {
    let (thumb_y, thumb_h) = area.vertical_thumb(viewport_rect.height)?;
    let rect = Rect {
        x: viewport_rect.x + viewport_rect.width - 8.0,
        y: viewport_rect.y + thumb_y,
        width: 6.0,
        height: thumb_h.max(20.0),
    };
    let spec = PartSpec::new(thumb_id).z_index(10).interactive(true).style(
        Style::new()
            .base(BoxStyle::new().bg(tokens.border_strong).radius(3.0))
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(tokens.border_hover),
            )
            .when(
                PartStateFlags::PRESSED,
                BoxStyle::new().bg(tokens.border_active),
            ),
    );
    Some((spec, rect))
}
