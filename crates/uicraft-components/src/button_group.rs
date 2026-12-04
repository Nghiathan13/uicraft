//! Neutral ButtonGroup recipe — seamless joined button strip (`h=32 · font=12 · r=8`).
//! Outer container provides the rounded hairline frame while inner buttons share clean 1px seams.
//! Grouped buttons keep their individual Tab stops and use normal Button activation.
//! Installed via `uicraft add button-group`.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonGroupPosition {
    Only,
    First,
    Middle,
    Last,
}

pub fn button_group_container_part(
    id: NodeId,
    aria_label: &'static str,
    tokens: &GeistTokens,
) -> PartSpec {
    let mut layout = flex_row(0.0);
    layout.size.height = taffy::Dimension::length(tokens.ctrl_height);

    PartSpec::new(id)
        .layout(layout)
        .semantics(SemanticsNode::new(id, Role::Group, aria_label))
        .style(
            tokens.themed_only(
                "button_group",
                Style::new().base(
                    BoxStyle::new()
                        .bg(tokens.surface_elevated)
                        .border(1.0, tokens.border)
                        .radius(tokens.radius_ctrl),
                ),
            ),
        )
}

fn fill_segment(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    position: ButtonGroupPosition,
    radius: f32,
    color: Color,
) {
    let round_left = matches!(
        position,
        ButtonGroupPosition::Only | ButtonGroupPosition::First
    );
    let round_right = matches!(
        position,
        ButtonGroupPosition::Only | ButtonGroupPosition::Last
    );
    let left_inset = if round_left { 1.0 } else { 0.0 };
    let right_inset = if round_right { 1.0 } else { 0.0 };
    let inner = Rect {
        x: rect.x + left_inset,
        y: rect.y + 1.0,
        width: rect.width - left_inset - right_inset,
        height: rect.height - 2.0,
    };
    if inner.width <= 0.0 || inner.height <= 0.0 {
        return;
    }
    let rounded = radius.min((inner.width.min(inner.height) * 0.5) as f32);
    if round_left == round_right {
        cx.fill_rounded_rect(inner, if round_left { rounded } else { 0.0 }, color);
        return;
    }
    let left = if round_left { rounded } else { 0.0 };
    let right = if round_right { rounded } else { 0.0 };
    let x0 = inner.x as f32;
    let y0 = inner.y as f32;
    let x1 = (inner.x + inner.width) as f32;
    let y1 = (inner.y + inner.height) as f32;
    let mut outline = VectorPath::builder();
    outline
        .move_to(x0 + left, y0)
        .line_to(x1 - right, y0)
        .quad_to(x1, y0, x1, y0 + right)
        .line_to(x1, y1 - right)
        .quad_to(x1, y1, x1 - right, y1)
        .line_to(x0 + left, y1)
        .quad_to(x0, y1, x0, y1 - left)
        .line_to(x0, y0 + left)
        .quad_to(x0, y0, x0 + left, y0)
        .close();
    cx.fill_path(outline.build(), PathFillRule::NonZero, color);
}

pub fn button_group_item_part(
    button: &Button,
    label: &'static str,
    position: ButtonGroupPosition,
    active: bool,
    width: f32,
    tokens: &GeistTokens,
) -> PartSpec {
    let show_left_divider = matches!(
        position,
        ButtonGroupPosition::Middle | ButtonGroupPosition::Last
    );
    let disabled = button.is_disabled();
    let radius = (tokens.radius_ctrl - 1.0).max(0.0);
    let hover = tokens.surface_hover;
    let pressed = tokens.surface_pressed;
    let selected = tokens.surface_active;
    let disabled_bg = tokens.surface_disabled;
    let border = tokens.border;
    let ring = tokens.ring;
    let foreground = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let text = TextStyle::new(tokens.font_size, GeistTokens::rgb(foreground))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
        .overflow(TextOverflow::Ellipsis);

    PartSpec::new(button.id())
        .layout(taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(width),
                height: taffy::Dimension::length(tokens.ctrl_height),
            },
            ..Default::default()
        })
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, button.is_pressed())
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(
            button
                .semantics_node(label, Rect::default())
                .with_focusable(!disabled),
        )
        .render_slot(move |cx, rect, state| {
            let fill = if state.is_disabled() {
                Some(disabled_bg)
            } else if state.is_pressed() {
                Some(pressed)
            } else if state.is_selected() {
                Some(selected)
            } else if state.is_hovered() {
                Some(hover)
            } else {
                None
            };
            if let Some(fill) = fill {
                fill_segment(cx, rect, position, radius, fill);
            }
            if show_left_divider {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x,
                        y: rect.y + 4.0,
                        width: 1.0,
                        height: (rect.height - 8.0).max(0.0),
                    },
                    0.0,
                    border,
                );
            }
            cx.draw_text_line(rect, label, text, TextAlign::Center);
            // Keep the ring inside this segment so its neighbors never overpaint it.
            if state.is_focus_visible() && rect.width > 4.0 && rect.height > 4.0 {
                cx.stroke_rounded_rect(
                    Rect {
                        x: rect.x + 2.0,
                        y: rect.y + 2.0,
                        width: rect.width - 4.0,
                        height: rect.height - 4.0,
                    },
                    (radius - 1.0).max(0.0),
                    2.0,
                    ring,
                );
            }
        })
}
