//! Neutral Combobox recipe — searchable input, floating option list & removable tag chips (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add combobox`. Override `[parts.combobox]` / `[parts.combobox_popup]` /
//! `[parts.combobox_option]` / `[parts.combobox_tag]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::{LucideIcon, disclosure_icon};
use super::tokens::{GeistTokens, ThemeRole};

const POPUP_PADDING: f64 = 4.0;
const EMPTY_STATE_TEXT: &str = "No matching options";

fn contrast_ring(tokens: &GeistTokens, bg: Color) -> Color {
    if meets_wcag(tokens.ring, tokens.canvas, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, tokens.surface, WcagLevel::UiComponent)
        && meets_wcag(tokens.ring, bg, WcagLevel::UiComponent)
    {
        tokens.ring
    } else {
        tokens.fg
    }
}

fn base_text_style(tokens: &GeistTokens, color: Color) -> TextStyle {
    TextStyle::new(tokens.font_size, GeistTokens::rgb(color))
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

fn resolved_text_style(base: TextStyle, resolved: &BoxStyle) -> TextStyle {
    TextStyle {
        size: resolved.font_size.unwrap_or(base.size),
        bold: resolved.font_bold.unwrap_or(base.bold),
        family: resolved.font_family.unwrap_or(base.family),
        weight: resolved.font_weight.or(base.weight),
        italic: resolved.font_italic.unwrap_or(base.italic),
        ..base
    }
}

pub fn combobox_input_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("combobox", ThemeRole::Input);
    if tokens.part("combobox").is_some() {
        return base;
    }
    let mut resting = base.resolve(&PartState::new());
    let resting_bg = match resting.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface_elevated,
    };
    let border = tokens.contrasting_border(
        resting.border_color,
        &[resting_bg, tokens.surface_hover, tokens.surface_active],
    );
    resting = resting
        .bg(resting_bg)
        .border(resting.border_width.unwrap_or(1.0).max(1.0), border)
        .radius(resting.radius.unwrap_or(tokens.radius_ctrl))
        .text_align(resting.text_align.unwrap_or(TextAlign::Left));
    if resting.text_color.is_none() {
        resting = resting.text(tokens.font_size, false, GeistTokens::rgb(tokens.fg));
    }

    let ring = contrast_ring(tokens, tokens.surface_active);
    base.base(resting)
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::OPEN,
            BoxStyle::new().bg(tokens.surface_active),
        )
        .when(
            PartStateFlags::FOCUSED,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
        )
        .when(
            PartStateFlags::INVALID,
            BoxStyle::new().border(1.0, tokens.danger),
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
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        )
}

pub fn combobox_popup_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("combobox_popup", ThemeRole::Overlay);
    if tokens.part("combobox_popup").is_some() {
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

pub fn combobox_option_style(tokens: &GeistTokens) -> Style {
    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::TRANSPARENT)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Left)
                .text(tokens.font_size, false, GeistTokens::rgb(tokens.fg)),
        )
        .when(
            PartStateFlags::HIGHLIGHTED,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::HOVER,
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
    tokens.themed_only("combobox_option", default)
}

pub fn combobox_tag_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("combobox_tag", ThemeRole::Control);
    if tokens.part("combobox_tag").is_some() {
        return base;
    }
    let mut resting = base.resolve(&PartState::new());
    let resting_bg = match resting.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface_elevated,
    };
    resting = resting
        .bg(resting_bg)
        .radius(resting.radius.unwrap_or(tokens.radius_ctrl))
        .text_align(TextAlign::Left);
    if resting.text_color.is_none() {
        resting = resting.text(tokens.font_size, false, GeistTokens::rgb(tokens.fg));
    }

    let ring = contrast_ring(tokens, tokens.surface_pressed);
    base.base(resting)
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(tokens.surface_hover),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(tokens.surface_pressed),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, ring),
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
                )
                .focus_ring(0.0, 0.0, Color::TRANSPARENT),
        )
}

pub fn combobox_input_part(
    combo: &Combobox,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label: Cow<'static, str> = if placeholder.is_empty() {
        Cow::Borrowed("Combobox")
    } else {
        Cow::Owned(placeholder.to_owned())
    };
    combobox_input_part_labelled(combo, label, None, placeholder, layout, tokens)
}

pub fn combobox_input_part_labelled(
    combo: &Combobox,
    label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = combo.is_disabled();
    let focused = combo.is_input_focused() && !disabled;
    let open = combo.is_open() && !disabled;
    let mut semantics = combo.input_semantics(label, placeholder, Rect::default());
    if let Some(label_id) = labelled_by {
        semantics = semantics.with_labelled_by([label_id]);
    }

    let text_color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg
    };
    let placeholder_color = if disabled {
        tokens.fg_disabled
    } else {
        tokens.fg_muted
    };
    let text_style = base_text_style(tokens, text_color);
    let placeholder_style = base_text_style(tokens, placeholder_color);
    let selection = Color::from_rgba8(tokens.accent.r, tokens.accent.g, tokens.accent.b, 92);

    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon_sz = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let right_inset = pad + icon_sz + gap;
    let query = combo.query().to_owned();
    let text_part = TextPart::editor(
        query.clone(),
        TextEditPaintStyle::new(text_style, selection, text_color),
        None,
        TextPartEditor {
            cursor: query.len(),
            preedit: None,
            focused,
            caret_visible: !disabled && combo.is_caret_visible(),
            multiline: false,
            placeholder: placeholder.to_owned(),
            placeholder_style,
            scroll_offset: Point::default(),
        },
    )
    .with_insets(0.0, right_inset, 0.0, pad);

    let chevron = Some(disclosure_icon(open).icon());
    let fg_muted = tokens.fg_muted;
    let fg_disabled = tokens.fg_disabled;

    PartSpec::new(combo.input_id())
        .layout(layout)
        .interactive(true)
        .text_input(!disabled)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Text
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(PartStateFlags::FOCUSED, focused)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text_part(text_part)
        .semantics(semantics)
        .style(combobox_input_style(tokens))
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let avail_w = (rect.width - 2.0 * pad).max(0.0);
            let slot_sz = icon_sz.min(rect.height).min(avail_w);
            if slot_sz > 0.0
                && let Some(icon) = &chevron
            {
                let color = if is_disabled { fg_disabled } else { fg_muted };
                cx.draw_svg(
                    Rect {
                        x: rect.x + rect.width - pad - slot_sz,
                        y: rect.y + (rect.height - slot_sz) * 0.5,
                        width: slot_sz,
                        height: slot_sz,
                    },
                    icon.clone(),
                    color,
                );
            }
        })
}

pub fn combobox_option_part(
    combo: &Combobox,
    item: &ComboboxItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let visible = combo.filtered_items();
    let mut semantics = SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone())
        .with_disabled(item.disabled)
        .with_selected(combo.is_selected(item.id));
    if let Some(pos) = visible.iter().position(|candidate| candidate.id == item.id) {
        semantics = semantics
            .with_pos_in_set(pos + 1)
            .with_set_size(visible.len());
    }
    build_option_part(
        combo,
        item.id,
        Cow::Owned(item.label.clone()),
        item.disabled,
        semantics,
        layout,
        tokens,
        combobox_option_style(tokens),
        Some(LucideIcon::Check.icon()),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_option_part(
    combo: &Combobox,
    id: NodeId,
    label: Cow<'static, str>,
    disabled: bool,
    semantics: SemanticsNode,
    layout: taffy::Style,
    tokens: &GeistTokens,
    style: Style,
    checkmark: Option<SvgIcon>,
) -> PartSpec {
    let selected = combo.is_selected(id);
    let highlighted = !disabled && combo.highlighted() == Some(id);
    let pressed = !disabled && combo.is_option_pressed(id);
    let style_for_paint = style.clone();
    let content_padding = f64::from(tokens.pad_x);
    let icon_size = f64::from(tokens.icon_size);
    let gap = f64::from(tokens.gap);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;
    let line_height = tokens.line_height;
    let base_label_style = base_text_style(tokens, fg);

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
                .with_flag(PartStateFlags::HIGHLIGHTED, highlighted)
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
                    bold: resolved.font_bold.unwrap_or(base_label_style.bold),
                    rgb: GeistTokens::rgb(text_color),
                    overflow: TextOverflow::Ellipsis,
                    ..resolved_text_style(base_label_style, &resolved)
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

pub fn combobox_tag_part(
    id: NodeId,
    label: impl Into<String>,
    disabled: bool,
    pressed: bool,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label_str = label.into();
    let aria_label = format!("Remove {label_str}");
    let style = combobox_tag_style(tokens);
    let style_for_paint = style.clone();
    let close_icon = Some(LucideIcon::X.icon());
    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon_sz = f64::from(tokens.icon_size);
    let fg = tokens.fg;
    let fg_disabled = tokens.fg_disabled;
    let line_height = tokens.line_height;
    let base_label_style = base_text_style(tokens, fg);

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
                .with_flag(PartStateFlags::PRESSED, !disabled && pressed),
        )
        .semantics(SemanticsNode::new(id, Role::Button, aria_label).with_disabled(disabled))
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
            let avail_w = (rect.width - 2.0 * pad).max(0.0);
            let slot_sz = icon_sz.min(rect.height).min(avail_w);
            let label_w = if label_str.is_empty() {
                0.0
            } else {
                (avail_w - slot_sz - gap).max(0.0)
            };
            let label_h = f64::from(line_height).min(rect.height);
            if label_w > 0.0 && label_h > 0.0 {
                let text_style = TextStyle {
                    rgb: GeistTokens::rgb(text_color),
                    overflow: TextOverflow::Ellipsis,
                    ..resolved_text_style(base_label_style, &resolved)
                };
                cx.draw_text_aligned(
                    Rect {
                        x: rect.x + pad,
                        y: rect.y + (rect.height - label_h) * 0.5,
                        width: label_w,
                        height: label_h,
                    },
                    label_str.clone(),
                    text_style,
                    TextAlign::Left,
                );
            }
            if slot_sz > 0.0
                && let Some(icon) = &close_icon
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + rect.width - pad - slot_sz,
                        y: rect.y + (rect.height - slot_sz) * 0.5,
                        width: slot_sz,
                        height: slot_sz,
                    },
                    icon.clone(),
                    text_color,
                );
            }
        })
}

/// Measure the natural width of a removable tag chip so its label and vector `×` fit without clipping.
pub fn measure_combobox_tag_width(
    label: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = combobox_tag_style(tokens);
    let base_style = base_text_style(tokens, tokens.fg);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let label_width = [
        PartStateFlags::NONE,
        PartStateFlags::HOVER,
        PartStateFlags::PRESSED,
    ]
    .into_iter()
    .map(|flags| {
        let resolved = style.resolve(&PartState::new().with_flag(flags, true));
        let text_style = resolved_text_style(base_style, &resolved);
        let metrics = engine.measure_text_aligned(label, text_style, TextAlign::Left, None, scale);
        (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
    })
    .fold(0.0, f64::max);

    let icon_sz = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let trailing = if label_width > 0.0 {
        icon_sz + f64::from(tokens.gap)
    } else {
        icon_sz
    };
    (label_width + trailing + 2.0 * f64::from(tokens.pad_x)).ceil()
}

/// Measure the natural popup width so checkmarks, option labels, and `"No matching options"` fit without clipping.
pub fn measure_combobox_popup_width(
    combo: &Combobox,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = combobox_option_style(tokens);
    let base_style = base_text_style(tokens, tokens.fg);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);

    let mut label_width: f64 = 0.0;
    for item in combo.items() {
        let states: &[PartStateFlags] = if item.disabled {
            &[PartStateFlags::DISABLED]
        } else {
            &[PartStateFlags::NONE, PartStateFlags::SELECTED]
        };
        let max_item_w = states
            .iter()
            .map(|&flags| {
                let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                let text_style = resolved_text_style(base_style, &resolved);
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

    let empty_resolved = style.resolve(&PartState::new());
    let empty_metrics = engine.measure_text_aligned(
        EMPTY_STATE_TEXT,
        resolved_text_style(base_style, &empty_resolved),
        TextAlign::Left,
        None,
        scale,
    );
    let empty_width = (f64::from(empty_metrics.width) * pixel_scale).ceil() / pixel_scale;

    let icon_size = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    let gap = f64::from(tokens.gap);
    let leading = if label_width > 0.0 {
        icon_size + gap
    } else {
        icon_size
    };
    let content_width = (label_width + leading).max(empty_width);
    (content_width + 2.0 * (POPUP_PADDING + f64::from(tokens.pad_x))).ceil()
}

/// Mount the floating `Role::Listbox` overlay and filtered `Role::ListboxOption` children (or empty state).
pub fn mount_combobox_popup(
    tree: &mut UnstyledTree,
    combo: &Combobox,
    popup_label: impl Into<Cow<'static, str>>,
    anchor: Rect,
    width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !combo.is_open() {
        return;
    }

    let visible = combo.filtered_items();
    let row_h = f64::from(tokens.ctrl_height);
    let padding = POPUP_PADDING;
    let vp_pad = combo.popup_options().viewport_padding;
    let available_w = (viewport.width - 2.0 * vp_pad).max(0.0);
    let popup_w = width.max(0.0).min(available_w);
    let rows = visible.len().max(1) as f64;
    let popup_h = rows * row_h + 2.0 * padding;
    let popup = combo
        .compute_popup_rect(
            anchor,
            Size {
                width: popup_w,
                height: popup_h,
            },
            viewport,
        )
        .rect;

    let mut nodes = combo
        .popup_semantics(popup_label, Rect::default(), |_| Rect::default())
        .into_iter();
    let Some(listbox_sem) = nodes.next() else {
        return;
    };

    let is_empty = visible.is_empty();
    let pad = f64::from(tokens.pad_x);
    let line_height = f64::from(tokens.line_height);
    let empty_style = base_text_style(tokens, tokens.fg_muted).overflow(TextOverflow::Ellipsis);

    tree.add_overlay(
        PartSpec::new(combo.popup_id())
            .z_index(24)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(listbox_sem)
            .style(combobox_popup_style(tokens))
            .render_slot(move |cx, rect, _| {
                if !is_empty {
                    return;
                }
                let inner_w = (rect.width - 2.0 * (padding + pad)).max(0.0);
                let lh = line_height.min((rect.height - 2.0 * padding).max(0.0));
                if inner_w > 0.0 && lh > 0.0 {
                    cx.draw_text_aligned(
                        Rect {
                            x: rect.x + padding + pad,
                            y: rect.y + (rect.height - lh) * 0.5,
                            width: inner_w,
                            height: lh,
                        },
                        EMPTY_STATE_TEXT,
                        empty_style,
                        TextAlign::Left,
                    );
                }
            }),
        popup,
    );

    let option_style = combobox_option_style(tokens);
    let checkmark = Some(LucideIcon::Check.icon());
    let inner_w = (popup.width - 2.0 * padding).max(0.0);

    for (index, (item, option_sem)) in visible.into_iter().zip(nodes).enumerate() {
        let row_rect = Rect {
            x: popup.x + padding,
            y: popup.y + padding + index as f64 * row_h,
            width: inner_w,
            height: row_h,
        };
        let part = build_option_part(
            combo,
            item.id,
            Cow::Owned(item.label.clone()),
            item.disabled,
            option_sem,
            taffy::Style::default(),
            tokens,
            option_style.clone(),
            checkmark.clone(),
        )
        .z_index(25);
        tree.add_overlay_child(combo.popup_id(), part, row_rect);
    }
}
