use uicraft::prelude::*;
use uicraft_components::{separator::separator_part, tokens::GeistTokens};

pub fn mount_preview(
    tree: &mut UnstyledTree,
    [heading, horizontal, left, vertical, right]: [NodeId; 5],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(260.0);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let height = line * 2.0 + gap * 2.0 + 1.0;
    let x = area.x + (area.width - width) * 0.5;
    let y = area.y + ((area.height - height) * 0.5).max(0.0);
    let half = (width - 1.0) * 0.5;
    let row_y = y + line + gap * 2.0 + 1.0;

    let style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg)
    };
    let label = |id, text| {
        PartSpec::new(id)
            .z_index(1)
            .semantics(SemanticsNode::new(id, Role::Label, text))
            .render_slot(move |cx, rect, _| cx.draw_text_centered_cow(rect, text, style))
    };
    let bounds = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    tree.add_overlay(label(heading, "Workspace"), bounds(x, y, width, line));
    tree.add_overlay(
        separator_part(&Separator::horizontal(horizontal), width as f32, tokens).z_index(1),
        bounds(x, y + line + gap, width, 1.0),
    );
    tree.add_overlay(label(left, "Personal"), bounds(x, row_y, half, line));
    tree.add_overlay(
        separator_part(&Separator::vertical(vertical), line as f32, tokens).z_index(1),
        bounds(x + half, row_y, 1.0, line),
    );
    tree.add_overlay(
        label(right, "Team"),
        bounds(x + half + 1.0, row_y, half, line),
    );
}
