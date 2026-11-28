//! Neutral RatingGroup recipe — interactive star rating (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add rating`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn rating_part(
    rating: &RatingGroup,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let filled = rating.display_value().floor() as usize;
    let max = rating.max_stars() as usize;
    let mut stars = String::with_capacity(max * 4);
    for idx in 0..max {
        if idx > 0 {
            stars.push(' ');
        }
        stars.push(if idx < filled { '★' } else { '☆' });
    }
    PartSpec::new(rating.id())
        .layout(layout)
        .interactive(true)
        .text(stars)
        .semantics(rating.semantics_node(label, Rect::default()))
        .style(tokens.interactive_style())
}
