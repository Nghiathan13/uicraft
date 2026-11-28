//! Neutral HoverCard recipe — rich preview surface with SafePolygon (`r=12 · font=12`).
//! Installed via `uicraft add hover-card`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn mount_hover_card(
    tree: &mut UnstyledTree,
    card: &HoverCard,
    title: &'static str,
    anchor: Rect,
    size: Size,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !card.is_open() {
        return;
    }
    let pos = card.compute_popup_rect(anchor, size, viewport);
    let mut spec = PartSpec::new(card.card_id())
        .z_index(26)
        .interactive(true)
        .text(title)
        .style(tokens.overlay_style());
    if let Some(sem) = card.semantics_node(title, pos.rect) {
        spec = spec.semantics(sem);
    }
    tree.add_overlay(spec, pos.rect);
}
