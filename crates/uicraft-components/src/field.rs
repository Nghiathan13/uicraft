//! Neutral Field recipe — label + description + validation error slot (`font=12 · lh=16`).
//! Installed via `uicraft add field`. Override `.style(tokens.themed_only("field", ...))` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn field_label_part(field: &Field, layout: taffy::Style, tokens: &GeistTokens) -> PartSpec {
    let text = if field.is_required() {
        format!("{} *", field.label())
    } else {
        field.label().to_string()
    };
    PartSpec::new(field.label_id())
        .layout(layout)
        .interactive(!field.is_disabled())
        .cursor(CursorIcon::Default)
        .text(text)
        .semantics(field.label_semantics(Rect::default()))
        .style(
            Style::new().base(
                BoxStyle::new()
                    .text(tokens.font_size, true, GeistTokens::rgb(tokens.fg))
                    .text_align(TextAlign::Left),
            ),
        )
}

/// Show the persistent helper text independently of validation errors.
pub fn field_description_part(
    field: &Field,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let node = field.description_semantics(Rect::default())?;
    Some(message_part(
        node,
        layout,
        tokens.font_size,
        tokens.fg_muted,
    ))
}

/// Show the current visible error as a single live message.
pub fn field_error_part(
    field: &Field,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let node = field.error_semantics(Rect::default())?;
    Some(message_part(node, layout, tokens.font_size, tokens.danger))
}

/// A single message slot that gives the current error priority over the helper.
/// Use `Field::decorate_control_with_messages` for the slot's actual ID.
pub fn field_message_part(
    field: &Field,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    field_error_part(field, layout.clone(), tokens)
        .or_else(|| field_description_part(field, layout, tokens))
}

fn message_part(
    node: SemanticsNode,
    layout: taffy::Style,
    font_size: f32,
    color: Color,
) -> PartSpec {
    PartSpec::new(node.id)
        .layout(layout)
        .text(node.label.clone())
        .semantics(node)
        .style(
            Style::new().base(
                BoxStyle::new()
                    .text(font_size, false, GeistTokens::rgb(color))
                    .text_align(TextAlign::Left),
            ),
        )
}
