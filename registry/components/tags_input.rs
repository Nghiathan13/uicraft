//! Neutral TagsInput recipe — chip pills + inline input (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add tags-input`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn tag_chip_style(tokens: &GeistTokens) -> Style {
    tokens.interactive_style()
}

pub fn tag_chip_part(
    tag: &TagItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(tag.remove_id)
        .layout(layout)
        .interactive(true)
        .text(format!("{} ×", tag.value))
        .semantics(SemanticsNode::new(
            tag.remove_id,
            Role::Button,
            format!("Remove {}", tag.value),
        ))
        .style(tag_chip_style(tokens))
}

pub fn tags_input_part(
    tags: &TagsInput,
    input_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = if tags.input_text().is_empty() {
        placeholder.to_string()
    } else {
        tags.input_text().to_string()
    };
    PartSpec::new(input_id)
        .layout(layout)
        .interactive(true)
        .text_input(true)
        .text(text)
        .style(
            Style::new()
                .base(
                    BoxStyle::new()
                        .bg(tokens.surface_elevated)
                        .border(1.0, tokens.border)
                        .radius(tokens.radius_ctrl)
                        .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
                )
                .when(
                    PartStateFlags::FOCUSED,
                    BoxStyle::new()
                        .border(1.0, tokens.ring)
                        .focus_ring(2.0, 2.0, tokens.ring),
                ),
        )
}
