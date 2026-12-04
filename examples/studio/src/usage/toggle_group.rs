use uicraft::prelude::*;
use uicraft_components::{
    toggle_group::{
        measure_toggle_group_item_width, toggle_group_container_part, toggle_group_item_part,
    },
    tokens::GeistTokens,
};

pub const GROUP_LABEL: &str = "Text formatting";
pub const ITEMS: [(&str, bool); 4] = [
    ("Bold", false),
    ("Italic", false),
    ("Strike", true),
    ("Underline", false),
];

pub fn create_toggle_group(group_id: NodeId, ids: [NodeId; 4]) -> ToggleGroup {
    let items = ids
        .into_iter()
        .zip(ITEMS)
        .map(|(id, (label, disabled))| ToggleGroupItem {
            id,
            label: label.into(),
            disabled,
        });
    ToggleGroup::new(
        group_id,
        items,
        SelectionMode::Multiple,
        Orientation::Horizontal,
    )
}

pub fn measure_item_widths(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> [f64; 4] {
    ITEMS.map(|(label, _)| measure_toggle_group_item_width(label, tokens, engine, scale))
}

pub fn mount_toggle_group(
    tree: &mut UnstyledTree,
    group: &ToggleGroup,
    area: Rect,
    widths: [f64; 4],
    tokens: &GeistTokens,
) {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let pad = (f64::from(tokens.pad_y) * 0.5).max(4.0);
    let gap = f64::from(tokens.gap).min((area.width - 2.0 * pad).max(0.0) / 3.0);
    let natural_items: f64 = widths.iter().sum();
    let avail_items = (area.width - 2.0 * pad - 3.0 * gap).max(0.0);
    let fit = if natural_items > 0.0 {
        (avail_items / natural_items).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let group_w = natural_items * fit + 3.0 * gap + 2.0 * pad;
    let group_h = ctrl_h + 2.0 * pad;
    let group_rect = Rect {
        x: area.x + ((area.width - group_w) * 0.5).max(0.0),
        y: area.y + ((area.height - group_h) * 0.5).max(0.0),
        width: group_w,
        height: group_h,
    };
    let container_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(group_w as f32),
            height: taffy::Dimension::length(group_h as f32),
        },
        ..Default::default()
    };
    tree.add_overlay(
        toggle_group_container_part(group, GROUP_LABEL, container_layout, tokens).z_index(1),
        group_rect,
    );

    let mut cur_x = group_rect.x + pad;
    for ((item, (label, _)), width) in group.items().iter().zip(ITEMS).zip(widths) {
        let item_w = width * fit;
        let item_rect = Rect {
            x: cur_x,
            y: group_rect.y + pad,
            width: item_w,
            height: ctrl_h,
        };
        let part = toggle_group_item_part(
            group,
            item.id,
            label,
            tokens.control_layout(item_w as f32),
            tokens,
        );
        tree.add_overlay_child(group.id(), part, item_rect);
        cur_x += item_w + gap;
    }
}

// Forward input to ToggleGroup::handle_event while keeping item labels constant per WAI-ARIA APG.
pub fn handle_event(group: &mut ToggleGroup, event: &InputEvent) -> Vec<Effect> {
    group.handle_event(event)
}
