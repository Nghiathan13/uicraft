//! Neutral Listbox recipe — selectable list container & rows (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add listbox`. Override `[parts.listbox]` / `[parts.listbox_option]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::{GeistTokens, ThemeRole};

const LISTBOX_PADDING: f64 = 4.0;

pub fn listbox_container_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("listbox", ThemeRole::Surface);
    if tokens.part("listbox").is_some() {
        return base;
    }
    let mut resolved = base.resolve(&PartState::new());
    let bg = match resolved.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    resolved = resolved.bg(bg).radius(tokens.radius_ctrl);
    base.base(resolved)
}

pub fn listbox_option_style(tokens: &GeistTokens) -> Style {
    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::SELECTED,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, -1.0, tokens.ring),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .text(
                    tokens.font_size,
                    false,
                    GeistTokens::rgb(tokens.fg_disabled),
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        );
    tokens.themed_only("listbox_option", default)
}

fn option_label_style(tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

/// Measure the natural width of `listbox` so every option fits its checkmark and label without clipping.
pub fn measure_listbox_width(
    listbox: &Listbox,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = listbox_option_style(tokens);
    let base_style = option_label_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let mut label_width: f64 = 0.0;
    for item in listbox.items() {
        let states: &[PartStateFlags] = if item.disabled {
            &[PartStateFlags::DISABLED]
        } else {
            &[PartStateFlags::NONE, PartStateFlags::SELECTED]
        };
        let max_item_w = states
            .iter()
            .map(|&flags| {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                let text_style = TextStyle {
                    size: resolved.font_size.unwrap_or(base_style.size),
                    bold: resolved.font_bold.unwrap_or(false),
                    family: resolved.font_family.unwrap_or(base_style.family),
                    weight: resolved.font_weight.or(base_style.weight),
                    italic: resolved.font_italic.unwrap_or(base_style.italic),
                    ..base_style
                };
                let metrics = engine.measure_text_aligned(
                    &item.label,
                    text_style,
                    TextAlign::Left,
                    None,
                    scale,
                );
                (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
            })
            .fold(0.0, f64::max);
        label_width = label_width.max(max_item_w);
    }

    let icon_size = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let gap = f64::from(tokens.gap);
    let leading = if label_width > 0.0 {
        icon_size + gap
    } else {
        icon_size
    };
    (label_width + leading + 2.0 * (LISTBOX_PADDING + f64::from(tokens.pad_x))).ceil()
}

pub fn listbox_height(listbox: &Listbox, tokens: &GeistTokens) -> f64 {
    let row_h = f64::from(tokens.ctrl_height);
    let rows = match listbox.orientation() {
        Orientation::Vertical => listbox.items().len().max(1) as f64,
        Orientation::Horizontal => 1.0,
    };
    rows * row_h + 2.0 * LISTBOX_PADDING
}

pub fn listbox_container_part(
    listbox: &Listbox,
    listbox_id: NodeId,
    label: impl Into<Cow<'static, str>>,
    tokens: &GeistTokens,
) -> PartSpec {
    PartSpec::new(listbox_id)
        .semantics(listbox.container_semantics(listbox_id, label, Rect::default()))
        .style(listbox_container_style(tokens))
}

pub fn listbox_option_part(
    listbox: &Listbox,
    id: NodeId,
    label: impl Into<String>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label_str = label.into();
    let semantics = listbox
        .items()
        .iter()
        .position(|item| item.id == id)
        .and_then(|index| listbox.option_semantics(index, Rect::default()))
        .map(|mut node| {
            if !label_str.is_empty() {
                node.label = label_str.clone().into();
            }
            node
        })
        .unwrap_or_else(|| {
            SemanticsNode::new(id, Role::ListboxOption, label_str.clone())
                .with_disabled(listbox.is_disabled(id))
                .with_selected(listbox.is_selected(id))
        });

    build_option_part(
        listbox,
        id,
        Cow::Owned(label_str),
        semantics,
        layout,
        tokens,
        listbox_option_style(tokens),
        Some(LucideIcon::Check.icon()),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_option_part(
    listbox: &Listbox,
    id: NodeId,
    label: Cow<'static, str>,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
    style: Style,
    checkmark: Option<SvgIcon>,
) -> PartSpec {
    let selected = listbox.is_selected(id);
    let disabled = listbox.is_disabled(id);
    let pressed = !disabled && listbox.is_pressed(id);
    let style_for_paint = style.clone();
    let content_padding = f64::from(tokens.pad_x);
    let icon_size = f64::from(tokens.icon_size);
    let gap = f64::from(tokens.gap);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;
    let line_height = tokens.line_height;
    let base_label_style = option_label_style(tokens);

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
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::SELECTED, selected)
                .with_flag(PartStateFlags::PRESSED, pressed),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let text_color = if is_disabled {
                fg_disabled
            } else {
                resolved
                    .text_color
                    .map_or(fg, |(r, g, b)| Color::from_rgb8(r, g, b))
            };
            let avail_w = (rect.width - 2.0 * content_padding).max(0.0);
            let slot_sz = icon_size.min(rect.height).min(avail_w);
            let mut text_x = rect.x + content_padding;
            let mut label_w = avail_w;
            if avail_w > 0.0 {
                if state.is_selected()
                    && slot_sz > 0.0
                    && let Some(icon) = &checkmark
                {
                    cx.draw_svg(
                        Rect {
                            x: text_x,
                            y: rect.y + (rect.height - slot_sz) * 0.5,
                            width: slot_sz,
                            height: slot_sz,
                        },
                        icon.clone(),
                        text_color,
                    );
                }
                let advance = (slot_sz + gap).min(avail_w);
                text_x += advance;
                label_w = (avail_w - advance).max(0.0);
            }
            let label_h = f64::from(line_height).min(rect.height);
            if label_w > 0.0 && label_h > 0.0 && !label.is_empty() {
                let text_style = TextStyle {
                    size: resolved.font_size.unwrap_or(base_label_style.size),
                    bold: resolved.font_bold.unwrap_or(base_label_style.bold),
                    family: resolved.font_family.unwrap_or(base_label_style.family),
                    weight: resolved.font_weight.or(base_label_style.weight),
                    italic: resolved.font_italic.unwrap_or(base_label_style.italic),
                    rgb: GeistTokens::rgb(text_color),
                    overflow: TextOverflow::Ellipsis,
                    ..base_label_style
                };
                cx.draw_text_aligned(
                    Rect {
                        x: text_x,
                        y: rect.y + (rect.height - label_h) * 0.5,
                        width: label_w,
                        height: label_h,
                    },
                    label.clone(),
                    text_style,
                    TextAlign::Left,
                );
            }
        })
}

/// Mount the `Role::Listbox` container and all `Role::ListboxOption` children with vector checkmarks.
pub fn mount_listbox(
    tree: &mut UnstyledTree,
    listbox: &Listbox,
    listbox_id: NodeId,
    label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    bounds: Rect,
    tokens: &GeistTokens,
) {
    let mut container_sem = listbox.container_semantics(listbox_id, label, Rect::default());
    if let Some(label_id) = labelled_by {
        container_sem = container_sem.with_labelled_by([label_id]);
    }
    tree.add_overlay(
        PartSpec::new(listbox_id)
            .z_index(1)
            .semantics(container_sem)
            .style(listbox_container_style(tokens)),
        bounds,
    );

    let option_style = listbox_option_style(tokens);
    let checkmark = Some(LucideIcon::Check.icon());
    let row_h = f64::from(tokens.ctrl_height);
    let inner_w = (bounds.width - 2.0 * LISTBOX_PADDING).max(0.0);
    let len = listbox.items().len().max(1) as f64;
    let col_w = inner_w / len;

    for (index, item) in listbox.items().iter().enumerate() {
        let Some(option_sem) = listbox.option_semantics(index, Rect::default()) else {
            continue;
        };
        let row_rect = match listbox.orientation() {
            Orientation::Vertical => Rect {
                x: bounds.x + LISTBOX_PADDING,
                y: bounds.y + LISTBOX_PADDING + index as f64 * row_h,
                width: inner_w,
                height: row_h,
            },
            Orientation::Horizontal => Rect {
                x: bounds.x + LISTBOX_PADDING + index as f64 * col_w,
                y: bounds.y + LISTBOX_PADDING,
                width: col_w,
                height: row_h,
            },
        };
        let part = build_option_part(
            listbox,
            item.id,
            Cow::Owned(item.label.clone()),
            option_sem,
            taffy::Style::default(),
            tokens,
            option_style.clone(),
            checkmark.clone(),
        )
        .z_index(2);
        tree.add_overlay_child(listbox_id, part, row_rect);
        tree.keep_focus_visible_on_press(item.id);
    }
}
