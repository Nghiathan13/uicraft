use uicraft::prelude::*;
use uicraft_components::{otp_input::otp_slot_part, tokens::GeistTokens};

pub const LABEL: &str = "Verification code";
pub const INSTRUCTIONS: &str = "Enter or paste all six digits.";

pub fn create_otp_input(group: NodeId, slots: [NodeId; 6]) -> OtpInput {
    OtpInput::new(group, slots.to_vec(), true)
}

// Use focused_slot or entry_slot for the one Tab stop. Forward input to OtpInput::handle_event.
pub fn mount_otp_input(
    tree: &mut UnstyledTree,
    otp: &OtpInput,
    [label, instructions]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let count = otp.slot_ids().len();
    if count == 0 {
        return;
    }
    let gap = f64::from(tokens.gap).min(area.width / (2.0 * count as f64));
    let spacing = gap * (count - 1) as f64;
    let size = f64::from(tokens.ctrl_height).min((area.width - spacing) / count as f64);
    let width = count as f64 * size + spacing;
    let line_height = f64::from(tokens.line_height);
    let height = size + 2.0 * (line_height + gap);
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - height) * 0.5).max(0.0);
    let row_y = y + line_height + gap;

    let bounds = Rect {
        x,
        y,
        width,
        height,
    };
    let group = otp
        .group_semantics(LABEL, bounds)
        .with_described_by([instructions]);
    tree.add_overlay(
        PartSpec::new(otp.root_id()).z_index(1).semantics(group),
        bounds,
    );
    let description = PartSpec::new(instructions).semantics(SemanticsNode::new(
        instructions,
        Role::Label,
        INSTRUCTIONS,
    ));
    for (part, text, color, top) in [
        (PartSpec::new(label), LABEL, tokens.fg, y),
        (
            description,
            INSTRUCTIONS,
            tokens.fg_muted,
            row_y + size + gap,
        ),
    ] {
        let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
            .overflow(TextOverflow::Ellipsis);
        tree.add_overlay(
            part.z_index(1)
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, text, style)),
            Rect {
                x,
                y: top,
                width,
                height: line_height,
            },
        );
    }
    for (index, &slot) in otp.slot_ids().iter().enumerate() {
        tree.add_overlay_child(
            otp.root_id(),
            otp_slot_part(otp, slot, index, tokens),
            Rect {
                x: x + index as f64 * (size + gap),
                y: row_y,
                width: size,
                height: size,
            },
        );
    }
}
