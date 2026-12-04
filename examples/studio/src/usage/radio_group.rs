use uicraft::{behaviors::FocusItem, prelude::*};
use uicraft_components::{
    radio_group::{
        measure_radio_width as measure_item_width, radio_group_container_part,
        radio_item_part_in_set,
    },
    tokens::GeistTokens,
};

pub const GROUP_LABEL: &str = "Execution backend";
pub const OPTIONS: [(&str, bool); 4] = [
    ("Automatic", false),
    ("GPU acceleration", false),
    ("Remote cluster", true),
    ("CPU software", false),
];

pub fn create_radio_group(ids: [NodeId; 4]) -> RadioGroup {
    let items = ids
        .into_iter()
        .zip(OPTIONS)
        .map(|(id, (_, disabled))| {
            if disabled {
                FocusItem::disabled(id)
            } else {
                FocusItem::enabled(id)
            }
        })
        .collect();
    RadioGroup::new(items, Orientation::Vertical, Some(ids[0]))
}

pub fn measure_radio_width(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> f64 {
    let label_width = {
        let scale = scale.max(0.01);
        let pixel_scale = f64::from(scale);
        let metrics = engine.measure_text_aligned(
            GROUP_LABEL,
            tokens.control_text(tokens.fg),
            TextAlign::Left,
            None,
            scale,
        );
        ((f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale).ceil()
    };
    OPTIONS
        .into_iter()
        .map(|(label, _)| measure_item_width(label, tokens, engine, scale))
        .fold(label_width, f64::max)
}

pub fn mount_radio_group(
    tree: &mut UnstyledTree,
    group: &RadioGroup,
    [group_id, label_id]: [NodeId; 2],
    area: Rect,
    width: f64,
    tokens: &GeistTokens,
) {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let label_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let row_w = width.min(area.width);
    let group_h = OPTIONS.len() as f64 * ctrl_h + (OPTIONS.len() - 1) as f64 * gap;
    let total_h = label_h + gap + group_h;
    let start_x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let label_rect = Rect {
        x: start_x,
        y: start_y,
        width: row_w,
        height: label_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .static_text(tokens.selectable_text(GROUP_LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let group_rect = Rect {
        x: start_x,
        y: label_rect.y + label_h + gap,
        width: row_w,
        height: group_h,
    };
    tree.add_overlay(
        radio_group_container_part(
            group,
            group_id,
            GROUP_LABEL,
            taffy::Style {
                size: taffy::Size {
                    width: taffy::Dimension::length(row_w as f32),
                    height: taffy::Dimension::length(group_h as f32),
                },
                ..Default::default()
            },
            tokens,
        )
        .z_index(1),
        group_rect,
    );

    let layout = tokens.control_layout(row_w as f32);
    let len = OPTIONS.len();
    for (index, (item, (label, disabled))) in group.items().iter().zip(OPTIONS).enumerate() {
        let row = Rect {
            x: group_rect.x,
            y: group_rect.y + index as f64 * (ctrl_h + gap),
            width: row_w,
            height: ctrl_h,
        };
        let part = radio_item_part_in_set(
            group,
            item.id,
            label,
            disabled,
            index + 1,
            len,
            layout.clone(),
            tokens,
        );
        tree.add_overlay_child(group_id, part, row);
    }
}

// Forward input to RadioGroup::handle_event and keep the host roving tab stop synchronized.
pub fn handle_event(group: &mut RadioGroup, event: &InputEvent) -> Vec<Effect> {
    group.handle_event(event)
}
