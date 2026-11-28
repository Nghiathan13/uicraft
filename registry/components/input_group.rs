//! Neutral InputGroup recipe — unified `h=32 · r=8` frame combining prefix/suffix addons + `TextInput`.
//! Installed via `uicraft add input-group`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn input_group_container_part(
    id: NodeId,
    aria_label: &'static str,
    width: f32,
    focused: bool,
    invalid: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_row(0.0);
    layout.size = taffy::Size {
        width: taffy::Dimension::length(width),
        height: taffy::Dimension::length(tokens.ctrl_height),
    };

    let style = Style::new()
        .base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new()
                .border(1.0, tokens.ring)
                .focus_ring(2.0, 2.0, tokens.ring),
        )
        .when(
            PartStateFlags::INVALID,
            BoxStyle::new().border(1.0, tokens.danger),
        );

    PartSpec::new(id)
        .layout(layout)
        .state(
            PartState::new()
                .with_flag(PartStateFlags::FOCUSED, focused)
                .with_flag(PartStateFlags::INVALID, invalid),
        )
        .semantics(SemanticsNode::new(id, Role::Group, aria_label))
        .style(style)
}

pub fn input_group_addon_part(
    id: NodeId,
    label: impl Into<String>,
    width: f32,
    leading: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let text = label.into();
    let t = *tokens;
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length((tokens.ctrl_height - 2.0).max(20.0)),
            },
            ..Default::default()
        })
        .text(text)
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted)),
        ))
        .render_slot(move |cx, rect, _| {
            let seam_x = if leading {
                rect.x + rect.width - 1.0
            } else {
                rect.x
            };
            cx.fill_rounded_rect(
                Rect {
                    x: seam_x,
                    y: rect.y + 4.0,
                    width: 1.0,
                    height: (rect.height - 8.0).max(0.0),
                },
                0.0,
                t.border,
            );
        })
}

pub fn input_group_input_part(
    input: &TextInput,
    aria_label: &'static str,
    placeholder: &str,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let display = if input.text().is_empty() {
        placeholder.to_string()
    } else {
        input.text().to_string()
    };
    let fg = if input.text().is_empty() {
        tokens.fg_muted
    } else {
        tokens.fg
    };

    PartSpec::new(input.id())
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length((tokens.ctrl_height - 2.0).max(20.0)),
            },
            ..Default::default()
        })
        .interactive(true)
        .text_input(true)
        .text(display)
        .semantics(input.semantics_node(aria_label, Rect::default()))
        .style(Style::new().base(
            BoxStyle::new()
                .bg(tokens.surface_elevated)
                .text(tokens.font_size, false, GeistTokens::rgb(fg)),
        ))
}
