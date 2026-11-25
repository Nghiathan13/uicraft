//! Geist Card recipe — clean hairline surface container.
//! Installed via `uicraft add card`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn card_style(tokens: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(tokens.surface)
            .border(1.0, tokens.border)
            .radius(tokens.radius_card),
    )
}

pub fn card_part(id: NodeId, layout: taffy::Style, tokens: &GeistTokens) -> PartSpec {
    PartSpec::new(id)
        .layout(layout)
        .style(card_style(tokens))
}
