use uicraft::prelude::*;
use uicraft_components::{
    badge::{badge_part, badge_size},
    tokens::GeistTokens,
};

pub const BADGE_LABEL: &str = "Beta";

pub fn measure_badge(tokens: &GeistTokens, text: &mut TextEngine, scale: f32) -> Size {
    badge_size(BADGE_LABEL, tokens, text, scale)
}

pub fn mount_badge(
    tree: &mut UnstyledTree,
    id: NodeId,
    area: Rect,
    size: Size,
    tokens: &GeistTokens,
) {
    let bounds = Rect {
        x: area.x + ((area.width - size.width) * 0.5).max(0.0),
        y: area.y + ((area.height - size.height) * 0.5).max(0.0),
        width: size.width,
        height: size.height,
    };
    let part = badge_part(id, BADGE_LABEL, Default::default(), tokens).z_index(1);
    tree.add_overlay(part, bounds);
}
