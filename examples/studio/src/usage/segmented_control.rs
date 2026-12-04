use uicraft::prelude::*;
use uicraft_components::{
    segmented_control::{segmented_group_part, segmented_item_part, segmented_item_size},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Calendar view";
pub const SEGMENTS: [(&str, &str, bool); 4] = [
    ("day", "Day", false),
    ("week", "Week", false),
    ("month", "Month", true),
    ("year", "Year", false),
];

pub fn create_segmented_control(group: NodeId, ids: [NodeId; 4]) -> SegmentedControl {
    let items = ids
        .into_iter()
        .zip(SEGMENTS)
        .map(|(id, (value, label, disabled))| {
            SegmentItem::new(id, value, label).with_disabled(disabled)
        });
    SegmentedControl::new(group, items, Some(ids[0]))
}

pub fn measure_segments(tokens: &GeistTokens, engine: &mut TextEngine, scale: f32) -> [f64; 4] {
    SEGMENTS.map(|(_, label, _)| segmented_item_size(label, tokens, engine, scale).width)
}

// Use the focused or checked item as the single tab stop and forward events to the control.
pub fn mount_segmented_control(
    tree: &mut UnstyledTree,
    control: &SegmentedControl,
    label_id: NodeId,
    area: Rect,
    widths: [f64; 4],
    tokens: &GeistTokens,
) {
    let height = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap) * 0.5;
    let gaps = (widths.len() - 1) as f64 * gap;
    let width = (widths.iter().sum::<f64>() + gaps).min(area.width.max(0.0));
    let (mut x, mut y) = (0.0, 0.0);
    let items = widths.map(|natural_width| {
        let item_width = natural_width.min(width);
        if x > 0.0 && x + item_width > width {
            x = 0.0;
            y += height + gap;
        }
        let item = Rect {
            x,
            y,
            width: item_width,
            height,
        };
        x += item_width + gap;
        item
    });
    let group_height = y + height;
    let label = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - group_height - line - 2.0 * gap) * 0.5).max(0.0),
        width,
        height: line,
    };
    let label_style = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label,
    );

    let group = Rect {
        y: label.y + line + 2.0 * gap,
        height: group_height,
        ..label
    };
    let id = control.group_id();
    let mut part =
        segmented_group_part(control, LABEL, tokens.control_layout(width as f32), tokens)
            .z_index(1);
    if let Some(semantics) = &mut part.semantics {
        semantics.label = "".into();
        semantics.labelled_by.push(label_id);
    }
    tree.add_overlay(part, group);
    for (item, mut rect) in control.items().iter().zip(items) {
        rect.x += group.x;
        rect.y += group.y;
        let part = segmented_item_part(
            control,
            item,
            tokens.control_layout(rect.width as f32),
            tokens,
        );
        tree.add_overlay_child(id, part, rect);
    }
}
