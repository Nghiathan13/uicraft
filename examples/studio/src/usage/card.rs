use uicraft::prelude::*;
use uicraft_components::{card::card_part, tokens::GeistTokens};

pub const TITLE: &str = "Workspace overview";
pub const DESCRIPTION: &str = "Models and tuning profiles for this workspace.";

fn title_style(tokens: &GeistTokens) -> TextStyle {
    let size = tokens.font_size + 2.0;
    TextStyle::new(size, GeistTokens::rgb(tokens.fg))
        .bold(true)
        .line_height((tokens.line_height + 2.0) / size)
        .overflow(TextOverflow::Ellipsis)
}

fn description_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis)
}

pub fn measure_card(tokens: &GeistTokens, text: &mut TextEngine, scale: f32) -> Size {
    let title = text.measure_text(TITLE, title_style(tokens), None, scale);
    let description = text.measure_text(DESCRIPTION, description_style(tokens), None, scale);
    Size {
        width: f64::from(title.width.max(description.width) + 4.0 * tokens.pad_x).ceil(),
        height: f64::from(2.0 * tokens.line_height + 2.0 + tokens.gap + 4.0 * tokens.pad_y),
    }
}

pub fn mount_card(
    tree: &mut UnstyledTree,
    [card, title, description]: [NodeId; 3],
    area: Rect,
    size: Size,
    heading_level: usize,
    tokens: &GeistTokens,
) {
    let width = size.width.min(area.width);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - size.height) * 0.5).max(0.0),
        width,
        height: size.height,
    };
    let surface = card_part(card, Default::default(), tokens)
        .z_index(1)
        .semantics(SemanticsNode::new(card, Role::Group, ""));
    tree.add_overlay(surface, bounds);

    let padding_x = 2.0 * f64::from(tokens.pad_x);
    let padding_y = 2.0 * f64::from(tokens.pad_y);
    let title_bounds = Rect {
        x: bounds.x + padding_x,
        y: bounds.y + padding_y,
        width: (bounds.width - 2.0 * padding_x).max(0.0),
        height: f64::from(tokens.line_height + 2.0),
    };
    let description_bounds = Rect {
        y: title_bounds.y + title_bounds.height + f64::from(tokens.gap),
        height: f64::from(tokens.line_height),
        ..title_bounds
    };
    let accent = tokens.accent;
    let selection = Color::from_rgba8(accent.r, accent.g, accent.b, 92);
    for (node, style, rect) in [
        (
            SemanticsNode::new(title, Role::Heading, TITLE).with_level(heading_level),
            title_style(tokens),
            title_bounds,
        ),
        (
            SemanticsNode::new(description, Role::Label, DESCRIPTION),
            description_style(tokens),
            description_bounds,
        ),
    ] {
        let label = node.label.clone();
        let part = PartSpec::new(node.id)
            .semantics(node)
            .text_part(TextPart::selectable(
                label,
                style,
                TextAlign::Left,
                selection,
            ));
        tree.add_overlay_child(card, part, rect);
    }
}
