use uicraft::prelude::*;
use uicraft_components::{editable::editable_part, tokens::GeistTokens};

pub const LABEL: &str = "Project title";
pub const TITLE: &str = "Studio workspace";
pub const EDIT_INSTRUCTIONS: &str = "Enter/click away to save. Esc cancels.";

pub fn create_editable(id: NodeId, platform: PlatformProfile, caret: TimerId) -> Editable {
    Editable::new(id, TITLE, platform).with_blink_timer(caret, CaretBlink::DEFAULT_INTERVAL_MS)
}

// Route events through handle_editable_with_modifiers using RuntimeCx::modifiers().
pub fn mount_editable(
    tree: &mut UnstyledTree,
    editable: &Editable,
    [label, instructions]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.clamp(0.0, 300.0);
    let line = f64::from(tokens.line_height);
    let height = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap);
    let instructions_height = 2.0 * line;
    // Reserve two lines so the field keeps its position when instructions appear.
    let label_bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y
            + ((area.height - height - line - instructions_height - 2.0 * gap) * 0.5).max(0.0),
        width,
        height: line,
    };
    let control_bounds = Rect {
        y: label_bounds.y + line + gap,
        height,
        ..label_bounds
    };
    let mut control = editable_part(editable, LABEL, tokens.control_layout(width as f32), tokens);
    if editable.is_editing()
        && let Some(node) = &mut control.semantics
    {
        node.label = "".into();
        node.labelled_by.push(label);
        node.described_by.push(instructions);
    }
    for (id, text, color, rect) in [
        (label, LABEL, tokens.fg, label_bounds),
        (
            instructions,
            EDIT_INSTRUCTIONS,
            tokens.fg_muted,
            Rect {
                y: control_bounds.y + height + gap,
                height: instructions_height,
                ..label_bounds
            },
        ),
    ] {
        if id == instructions && !editable.is_editing() {
            continue;
        }
        let style = TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
            .line_height(tokens.line_height / tokens.font_size.max(1.0))
            .overflow(TextOverflow::Ellipsis);
        tree.add_overlay(
            PartSpec::new(id)
                .z_index(1)
                .semantics(SemanticsNode::new(id, Role::Label, text))
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, text, style)),
            rect,
        );
    }
    tree.add_overlay(control.z_index(1), control_bounds);
}
