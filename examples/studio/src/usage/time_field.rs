use uicraft::prelude::*;
use uicraft_components::{
    time_field::{
        mount_time_field_segments_with_error, time_field_feedback_part, time_field_size_for_width,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "Meeting time";

pub fn create_time_field(id: NodeId) -> TimeField {
    TimeField::new(id, TimeValue::new(14, 30, 0))
        .with_hour_cycle(HourCycle::H24)
        .with_seconds(true)
}

// Use active_segment_id for the one Tab stop. Route input to TimeField::handle_segment_event.
pub fn mount_time_field(
    tree: &mut UnstyledTree,
    field: &TimeField,
    segment_ids: [NodeId; 4],
    [label_id, readout_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let size = time_field_size_for_width(field, area.width, tokens);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let has_error = field.error_segment().is_some();
    let feedback_height = 2.0 * line;
    let label = Rect {
        x: area.x + (area.width - size.width) * 0.5,
        y: area.y
            + ((area.height - size.height - line - feedback_height - 2.0 * gap) * 0.5).max(0.0),
        width: size.width,
        height: line,
    };
    let control = Rect {
        y: label.y + line + gap,
        height: size.height,
        ..label
    };
    let feedback = Rect {
        x: if has_error { area.x } else { label.x },
        y: control.y + size.height + gap,
        width: if has_error { area.width } else { label.width },
        height: feedback_height,
    };
    let title_style = tokens
        .control_text(tokens.fg)
        .overflow(TextOverflow::Ellipsis);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, title_style, TextAlign::Left)),
        label,
    );
    mount_time_field_segments_with_error(
        tree,
        field,
        segment_ids,
        LABEL,
        [Some(label_id), Some(readout_id)],
        control,
        tokens,
    );

    tree.add_overlay(
        time_field_feedback_part(field, readout_id, tokens).z_index(1),
        feedback,
    );
}
