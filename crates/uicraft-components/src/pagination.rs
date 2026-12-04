//! Neutral Pagination recipe — `32x32` page buttons (`font=12 · r=8`).
//! Installed via `uicraft add pagination`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn pagination_button_part(
    id: NodeId,
    label: impl Into<String>,
    selected: bool,
    disabled: bool,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = label.into();
    let name = if label.parse::<usize>().is_ok() {
        format!("Page {label}")
    } else {
        label.clone()
    };
    let node = SemanticsNode::new(id, Role::Button, name)
        .with_current_page(selected)
        .with_disabled(disabled);
    button_part(node, label, false, tokens.icon_control_layout(), tokens)
}

pub fn pagination_navigation_part(pagination: &Pagination, label: &'static str) -> PartSpec {
    PartSpec::new(pagination.id())
        .semantics(pagination.navigation_semantics(label, Rect::default()))
}

pub fn pagination_control_part(
    pagination: &Pagination,
    id: NodeId,
    label: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> Option<PartSpec> {
    let node = pagination.button_semantics(id, Rect::default())?;
    Some(button_part(
        node,
        label.into(),
        pagination.pressed() == Some(id),
        layout,
        tokens,
    ))
}

fn button_part(
    node: SemanticsNode,
    label: String,
    pressed: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let current = node.current_page;
    let disabled = node.disabled;
    PartSpec::new(node.id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, current)
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label)
        .semantics(node)
        .style(
            tokens.themed("pagination", ThemeRole::Control).when(
                PartStateFlags::SELECTED,
                BoxStyle::new()
                    .bg(tokens.surface_active)
                    .text_color(GeistTokens::rgb(tokens.fg)),
            ),
        )
}

pub fn pagination_ellipsis_part(id: NodeId, tokens: &GeistTokens) -> PartSpec {
    let text = tokens.control_text(tokens.fg_muted);
    PartSpec::new(id).render_slot(move |cx, rect, _| {
        cx.draw_text_line(rect, "…", text, TextAlign::Center);
    })
}
