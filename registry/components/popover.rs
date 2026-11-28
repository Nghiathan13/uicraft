//! Neutral Popover recipe — anchored floating surface (`r=12 · font=12`).
//! Installed via `uicraft add popover`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn popover_surface_style(tokens: &GeistTokens) -> Style {
    tokens.overlay_style()
}

pub fn mount_popover(
    tree: &mut UnstyledTree,
    popover: &Popover,
    content_id: NodeId,
    anchor: Rect,
    content_size: Size,
    viewport: Size,
    title: impl Into<String>,
    tokens: &GeistTokens,
) {
    if !popover.is_open() {
        return;
    }
    let pos = popover.compute_popup_rect(anchor, content_size, viewport);
    tree.add_overlay(
        PartSpec::new(content_id)
            .z_index(24)
            .interactive(true)
            .text(title.into())
            .style(popover_surface_style(tokens)),
        pos.rect,
    );
}
