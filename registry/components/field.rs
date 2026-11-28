//! Neutral Field recipe — label + description + validation error slot (`font=12 · lh=16`).
//! Installed via `uicraft add field`. Override `.style(...)` freely whenever needed.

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
        .text(text)
        .semantics(SemanticsNode::new(field.label_id(), Role::Label, field.label().to_string()))
        .style(Style::new().base(BoxStyle::new().text(
            tokens.font_size,
            true,
            GeistTokens::rgb(tokens.fg),
        )))
}

pub fn field_message_part(
    field: &Field,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    if let (Some(err_id), Some(err_msg)) = (field.error_id(), field.visible_error()) {
        return Some(
            PartSpec::new(err_id)
                .layout(layout)
                .text(err_msg.to_string())
                .semantics(SemanticsNode::new(err_id, Role::Alert, err_msg.to_string()))
                .style(Style::new().base(BoxStyle::new().text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.danger),
                ))),
        );
    }
    if let (Some(desc_id), Some(desc)) = (field.description_id(), field.description()) {
        return Some(
            PartSpec::new(desc_id)
                .layout(layout)
                .text(desc.to_string())
                .semantics(SemanticsNode::new(desc_id, Role::Label, desc.to_string()))
                .style(Style::new().base(BoxStyle::new().text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_muted),
                ))),
        );
    }
    None
}
