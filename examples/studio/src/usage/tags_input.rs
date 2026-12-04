use uicraft::prelude::*;
use uicraft_components::{
    tags_input::{tag_chip_size, tag_remove_part, tags_input_part, tags_input_status_part},
    tokens::GeistTokens,
};

pub const GROUP_LABEL: &str = "Tags";
pub const INPUT_LABEL: &str = "Add tag";
pub const INSTRUCTIONS: &str = "Press Enter or comma to add. Up to 8 unique tags.";

pub fn create_tags_input(
    group: NodeId,
    input: NodeId,
    remove_id_base: u64,
    blink: TimerId,
) -> TagsInput {
    TagsInput::new(group, input, remove_id_base)
        .with_initial_tags(["rust", "reka-ui", "wgpu"])
        .with_max_tags(8)
        .with_blink_timer(blink, CaretBlink::DEFAULT_INTERVAL_MS)
}

pub fn measure_chips(
    tags: &TagsInput,
    tokens: &GeistTokens,
    text: &mut TextEngine,
    scale: f32,
) -> Vec<(NodeId, f64)> {
    tags.tags()
        .iter()
        .map(|tag| (tag.remove_id, tag_chip_size(tag, tokens, text, scale).width))
        .collect()
}

// Tab through the remove buttons and the field. Forward events with handle_tags_input.
pub fn mount_tags_input(
    tree: &mut UnstyledTree,
    tags: &TagsInput,
    [label, instructions, status]: [NodeId; 3],
    area: Rect,
    sizes: &[(NodeId, f64)],
    tokens: &GeistTokens,
) {
    let width = area.width.min(384.0);
    let row_h = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let row_gap = gap * 0.5;
    let field_block = row_h + 2.0 * (line + row_gap);
    let rows = ((area.height - field_block) / (row_h + row_gap)).max(1.0) as usize;
    let columns = tags.tags().len().div_ceil(rows).max(1);
    let chip_limit = ((width + gap) / columns as f64 - gap).max(0.0);
    let mut x = 0.0;
    let mut y = 0.0;
    let mut chips = Vec::with_capacity(tags.tags().len());
    for tag in tags.tags() {
        let chip_width = sizes
            .iter()
            .find(|(id, _)| *id == tag.remove_id)
            .map_or(96.0, |(_, width)| *width)
            .min(chip_limit);
        if x > 0.0 && x + chip_width > width {
            x = 0.0;
            y += row_h + row_gap;
        }
        chips.push((
            tag,
            Rect {
                x,
                y,
                width: chip_width,
                height: row_h,
            },
        ));
        x += chip_width + gap;
    }
    let label_y = if chips.is_empty() {
        0.0
    } else {
        y + row_h + row_gap
    };
    let height = label_y + field_block;
    let bounds = Rect {
        x: area.x + ((area.width - width) * 0.5).max(0.0),
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height,
    };
    let group = tags.group_semantics(GROUP_LABEL, bounds);
    tree.add_overlay(
        PartSpec::new(tags.group_id()).z_index(1).semantics(group),
        bounds,
    );
    for (tag, mut rect) in chips {
        rect.x += bounds.x;
        rect.y += bounds.y;
        let part = tag_remove_part(tags, tag, tokens.control_layout(rect.width as f32), tokens);
        tree.add_overlay_child(tags.group_id(), part, rect);
    }

    let label_bounds = Rect {
        y: bounds.y + label_y,
        height: line,
        ..bounds
    };
    let input_bounds = Rect {
        y: label_bounds.y + line + row_gap,
        height: row_h,
        ..bounds
    };
    let mut field = tags_input_part(
        tags,
        tags.input_id(),
        "",
        tokens.control_layout(width as f32),
        tokens,
    );
    if let Some(semantics) = field.semantics.as_mut() {
        semantics.label = "".into();
        semantics.labelled_by.push(label);
        semantics.described_by.push(instructions);
        if semantics.invalid == Some(InvalidState::True) {
            semantics.error_message = Some(status);
        }
    }
    tree.add_overlay_child(tags.group_id(), field, input_bounds);

    let status_bounds = Rect {
        y: input_bounds.y + row_h + row_gap,
        ..label_bounds
    };
    let status = tags_input_status_part(tags, status, tokens).z_index(1);
    let shows_status = status
        .semantics
        .as_ref()
        .is_some_and(|node| !node.label.is_empty());
    for (id, text, color, rect) in [
        (label, INPUT_LABEL, tokens.fg, label_bounds),
        (instructions, INSTRUCTIONS, tokens.fg_muted, status_bounds),
    ] {
        let style = tokens.control_text(color).overflow(TextOverflow::Ellipsis);
        let visible = id != instructions || !shows_status;
        tree.add_overlay(
            PartSpec::new(id)
                .z_index(1)
                .semantics(SemanticsNode::new(id, Role::Label, text))
                .render_slot(move |cx, rect, _| {
                    if visible {
                        cx.draw_text_left_cow(rect, text, style);
                    }
                }),
            rect,
        );
    }
    tree.add_overlay(status, status_bounds);
}
