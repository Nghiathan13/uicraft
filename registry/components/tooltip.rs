//! Neutral Tooltip recipe — compact anchored floating hint (`font=12 · r=8`).
//! Installed via `uicraft add tooltip`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tooltip_style(tokens: &GeistTokens) -> Style {
    Style::new().base(
        BoxStyle::new()
            .bg(tokens.surface_elevated)
            .border(1.0, tokens.border_strong)
            .radius(tokens.radius_ctrl)
            .shadow(12.0, 0.0, 4.0, Color::from_rgba8(0, 0, 0, 120))
            .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
    )
}

pub fn mount_tooltip(
    tree: &mut UnstyledTree,
    tooltip: &Tooltip,
    tooltip_id: NodeId,
    text: &'static str,
    anchor: Rect,
    size: Size,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !tooltip.is_open() {
        return;
    }
    let pos = tooltip.compute_popup_rect(anchor, size, viewport);
    tree.add_overlay(
        PartSpec::new(tooltip_id)
            .z_index(35)
            .text(text)
            .semantics(SemanticsNode::new(tooltip_id, Role::Tooltip, text))
            .style(tooltip_style(tokens)),
        pos.rect,
    );
}
