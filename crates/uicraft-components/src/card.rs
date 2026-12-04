//! Neutral Card recipe — clean hairline surface container (`r=12`, 1px border).
//! Installed via `uicraft add card`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn card_style(tokens: &GeistTokens) -> Style {
    tokens.themed("card", ThemeRole::Surface)
}

/// Build a surface for content. Choose the group's semantics and heading level when mounting it.
pub fn card_part(id: NodeId, layout: taffy::Style, tokens: &GeistTokens) -> PartSpec {
    PartSpec::new(id).layout(layout).style(card_style(tokens))
}
