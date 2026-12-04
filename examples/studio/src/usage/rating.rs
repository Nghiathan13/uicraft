use uicraft::prelude::*;
use uicraft_components::{
    rating::{rating_part, rating_size},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Product rating";

pub fn create_rating(id: NodeId) -> RatingGroup {
    RatingGroup::new(id, 5, 4.5).with_allow_half(true)
}

// Forward events with the bounds of the same rating part. Its stars share one tab stop.
pub fn mount_rating(
    tree: &mut UnstyledTree,
    rating: &RatingGroup,
    [label_id, readout_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let size = rating_size(rating, tokens);
    let width = size.width.min(area.width);
    let line = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let label = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - size.height - 2.0 * (line + gap)) * 0.5).max(0.0),
        width,
        height: line,
    };
    let control = Rect {
        y: label.y + line + gap,
        height: size.height,
        ..label
    };
    let readout = Rect {
        y: control.y + size.height + gap,
        ..label
    };
    let title_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, title_style, TextAlign::Left)),
        label,
    );
    let mut part =
        rating_part(rating, LABEL, tokens.control_layout(width as f32), tokens).z_index(1);
    if let Some(node) = &mut part.semantics {
        node.label = "".into();
        node.labelled_by.push(label_id);
    }
    tree.add_overlay(part, control);

    let text = rating.value_text();
    let readout_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted));
    tree.add_overlay(
        PartSpec::new(readout_id)
            .z_index(1)
            .render_slot(move |cx, rect, _| cx.draw_text_left(rect, &text, readout_style)),
        readout,
    );
}
