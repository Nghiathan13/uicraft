use uicraft::prelude::*;
use uicraft_components::{
    number_input::{number_input_field_part, number_input_step_part},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Batch size";
const RANGE: &str = "1 to 100";
const INVALID: &str = "Enter a number from 1 to 100.";

pub fn create_number_input([field, minus, plus]: [NodeId; 3], blink: TimerId) -> NumberInput {
    NumberInput::new(field, plus, minus, 1.0, 100.0, 1.0, 42.0)
        .with_blink_timer(blink, CaretBlink::DEFAULT_INTERVAL_MS)
}

// Put only the field in sequential focus order. Route events with handle_number_input.
pub fn mount_number_input(
    tree: &mut UnstyledTree,
    number: &NumberInput,
    [label_id, range_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(208.0);
    let height = f64::from(tokens.ctrl_height);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap).min(width * 0.125);
    let step = height.min(width * 0.25);
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - height - 2.0 * (line + gap)) * 0.5).max(0.0);
    let row_y = y + line + gap;
    let valid = number.draft_value().is_some();
    let hint = if valid { RANGE } else { INVALID };
    for (id, label, color, y) in [
        (label_id, LABEL, tokens.fg, y),
        (
            range_id,
            hint,
            if valid {
                tokens.fg_muted
            } else {
                tokens.danger
            },
            row_y + height + gap,
        ),
    ] {
        let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
            .overflow(TextOverflow::Ellipsis);
        tree.add_overlay(
            PartSpec::new(id)
                .z_index(1)
                .semantics(SemanticsNode::new(id, Role::Label, label))
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, label, style)),
            Rect {
                x,
                y,
                width,
                height: line,
            },
        );
    }
    let field = Rect {
        x: x + step + gap,
        y: row_y,
        width: width - 2.0 * (step + gap),
        height,
    };
    let mut part = number_input_field_part(
        number,
        number.input_id(),
        LABEL,
        tokens.control_layout(field.width as f32),
        tokens,
    )
    .z_index(1);
    if let Some(semantics) = part.semantics.as_mut() {
        semantics.label = "".into();
        semantics.labelled_by.push(label_id);
        if valid {
            semantics.described_by.push(range_id);
        } else {
            semantics.error_message = Some(range_id);
        }
    }
    tree.add_overlay(part, field);
    for (id, symbol, label, button_x) in [
        (number.decrement_id(), "−", "Decrease batch size", x),
        (
            number.increment_id(),
            "+",
            "Increase batch size",
            x + width - step,
        ),
    ] {
        tree.add_overlay(
            number_input_step_part(number, id, symbol, label, tokens).z_index(1),
            Rect {
                x: button_x,
                y: row_y,
                width: step,
                height,
            },
        );
    }
}
