//! Neutral RadioGroup recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8 · icon=16 · gap=8`.
//! Installed via `uicraft add radio-group`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn radio_item_style(tokens: &GeistTokens) -> Style {
    tokens
        .part("radio_group")
        .or_else(|| tokens.part("switch"))
        .unwrap_or_else(|| {
            tokens
                .switch_style()
                .when(
                    PartStateFlags::PRESSED,
                    BoxStyle::new().bg(tokens.surface_pressed),
                )
                .when(
                    PartStateFlags::DISABLED,
                    BoxStyle::new()
                        .bg(tokens.surface_disabled)
                        .border(1.0, tokens.border_disabled)
                        .text(
                            tokens.font_size,
                            false,
                            GeistTokens::rgb(tokens.fg_disabled),
                        ),
                )
        })
}

/// Natural width for a radio item control: `pad_x + indicator + gap + label + pad_x`.
pub fn measure_radio_width(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let text = tokens.control_text(tokens.fg);
    let metrics = engine.measure_text_aligned(label, text, TextAlign::Left, None, scale);
    let label_width = (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale;
    let indicator = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let content = if label.is_empty() {
        indicator
    } else {
        indicator + f64::from(tokens.gap) + label_width
    };
    (content + 2.0 * f64::from(tokens.pad_x)).ceil()
}

pub fn radio_group_semantics(
    group: &RadioGroup,
    group_id: NodeId,
    group_label: impl Into<Cow<'static, str>>,
    item_ids: impl IntoIterator<Item = NodeId>,
) -> SemanticsNode {
    SemanticsNode::new(group_id, Role::RadioGroup, group_label)
        .with_orientation(group.orientation())
        .with_children(item_ids)
}

pub fn radio_group_container_part(
    group: &RadioGroup,
    group_id: NodeId,
    group_label: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let part = PartSpec::new(group_id)
        .layout(layout)
        .semantics(radio_group_semantics(
            group,
            group_id,
            group_label,
            group.items().iter().map(|item| item.id),
        ));
    match tokens.part("radio_group_container") {
        Some(style) => part.style(style),
        None => part,
    }
}

pub fn radio_item_part(
    group: &RadioGroup,
    id: NodeId,
    label: &'static str,
    disabled: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let pos = group.items().iter().position(|item| item.id == id);
    let set_size = group.items().len();
    build_radio_item_part(
        group,
        id,
        label,
        disabled,
        pos.map(|idx| (idx + 1, set_size)),
        layout,
        tokens,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn radio_item_part_in_set(
    group: &RadioGroup,
    id: NodeId,
    label: &'static str,
    disabled: bool,
    pos_in_set: usize,
    set_size: usize,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    build_radio_item_part(
        group,
        id,
        label,
        disabled,
        Some((pos_in_set, set_size)),
        layout,
        tokens,
    )
}

fn build_radio_item_part(
    group: &RadioGroup,
    id: NodeId,
    label: &'static str,
    disabled: bool,
    set_pos: Option<(usize, usize)>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let selected = group.is_selected(id);
    let disabled = disabled || group.is_disabled(id);
    let enabled_fg = tokens.fg;
    let disabled_fg = tokens.fg_disabled;
    let text = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(if disabled { disabled_fg } else { enabled_fg })
    };
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let box_size = f64::from(tokens.icon_size);
    let line_height = f64::from(tokens.line_height);
    let primary_bg = tokens.primary_bg;
    let primary_fg = tokens.primary_fg;
    let surface = tokens.surface;
    let unselected_border = tokens.fg_muted;
    let disabled_fill = tokens.border_disabled;

    let mut semantics = SemanticsNode::new(id, Role::Radio, label)
        .with_checked(if selected {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        })
        .with_disabled(disabled);
    if let Some((pos_in_set, set_size)) = set_pos {
        semantics = semantics
            .with_pos_in_set(pos_in_set)
            .with_set_size(set_size);
    }

    PartSpec::new(id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::CHECKED, selected)
                .with_flag(PartStateFlags::PRESSED, group.is_pressed(id))
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(radio_item_style(tokens))
        .render_slot(move |cx, rect, state| {
            let available = (rect.width - 2.0 * pad).max(0.0);
            let box_sz = box_size.min(rect.height).min(available);
            let circle_rect = Rect {
                x: rect.x + pad,
                y: rect.y + (rect.height - box_sz) * 0.5,
                width: box_sz,
                height: box_sz,
            };
            let is_disabled = disabled || state.is_disabled();
            if box_sz > 0.0 {
                let circle_radius = (box_sz * 0.5) as f32;
                let is_selected =
                    state.flags.contains(PartStateFlags::SELECTED) || state.is_checked();
                if is_selected {
                    let fill_color = if is_disabled {
                        disabled_fill
                    } else {
                        primary_bg
                    };
                    let dot_color = if is_disabled { disabled_fg } else { primary_fg };
                    cx.fill_rounded_rect(circle_rect, circle_radius, fill_color);
                    let dot_sz = 6.0_f64.min(box_sz);
                    let dot_rect = Rect {
                        x: circle_rect.x + (box_sz - dot_sz) * 0.5,
                        y: circle_rect.y + (box_sz - dot_sz) * 0.5,
                        width: dot_sz,
                        height: dot_sz,
                    };
                    cx.fill_rounded_rect(dot_rect, (dot_sz * 0.5) as f32, dot_color);
                } else {
                    if !is_disabled {
                        cx.fill_rounded_rect(circle_rect, circle_radius, surface);
                    }
                    let border_color = if is_disabled {
                        disabled_fill
                    } else {
                        unselected_border
                    };
                    cx.stroke_rounded_rect(circle_rect, circle_radius, 1.5, border_color);
                }
            }

            let label_height = line_height.min(rect.height);
            let label_width = (available - box_sz - gap).max(0.0);
            if label_width > 0.0 && !label.is_empty() {
                let mut label_style = text;
                label_style.rgb =
                    GeistTokens::rgb(if is_disabled { disabled_fg } else { enabled_fg });
                cx.draw_text_left_cow(
                    Rect {
                        x: circle_rect.x + box_sz + gap,
                        y: rect.y + (rect.height - label_height) * 0.5,
                        width: label_width,
                        height: label_height,
                    },
                    label,
                    label_style,
                );
            }
        })
}
