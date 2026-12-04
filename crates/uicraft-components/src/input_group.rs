//! Neutral InputGroup recipe — unified `h=32 · r=8` frame combining prefix/suffix addons + `TextInput`.
//! Installed via `uicraft add input-group`. Prepare text parts after layout and route
//! events with `handle_text_input`. Describe meaningful affixes on the textbox.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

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

    let style = tokens.themed("input_group", ThemeRole::Input).when(
        PartStateFlags::INVALID,
        BoxStyle::new().border(1.0, tokens.danger),
    );

    PartSpec::new(id)
        .layout(layout)
        // The frame follows the child editor's focus-visible rule.
        .text_input(true)
        .cursor(CursorIcon::Default)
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
    let border = tokens.border;
    PartSpec::new(id)
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(tokens.ctrl_height),
            },
            ..Default::default()
        })
        .text(text)
        .style(
            Style::new().base(
                BoxStyle::new()
                    .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg_muted))
                    .text_overflow(TextOverflow::Ellipsis),
            ),
        )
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
                border,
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
    let disabled = input.is_disabled();
    let fg = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };

    let line_height = tokens.line_height / tokens.font_size.max(1.0);
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);
    let text = editor_text_part(
        input,
        placeholder,
        TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg_muted))
            .line_height(line_height),
        TextEditPaintStyle::new(
            TextStyle::new(tokens.font_size, GeistTokens::rgb(fg)).line_height(line_height),
            selection,
            fg,
        ),
    )
    .with_insets(0.0, f64::from(tokens.pad_x), 0.0, f64::from(tokens.pad_x));
    let mut semantics = input
        .semantics_node(aria_label, Rect::default())
        .with_focusable(!disabled);
    if !placeholder.is_empty() {
        semantics = semantics.with_placeholder(placeholder);
    }
    PartSpec::new(input.id())
        .layout(tokens.control_layout(width))
        .interactive(!disabled)
        .text_input(true)
        .state(PartState::new().with_flag(PartStateFlags::DISABLED, disabled))
        .text_part(text)
        .semantics(semantics)
}
