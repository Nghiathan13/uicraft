//! Neutral DatePicker recipe — trigger (`h=32 · font=12 · r=8`) + anchored calendar dialog.
//! Installed via `uicraft add date-picker`. Override `[parts.date_picker]` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::calendar::{CalendarIds, calendar_control_style, calendar_size, mount_calendar_dialog};
use super::icons::{LucideIcon, disclosure_icon};
use super::tokens::GeistTokens;

fn verified_fg(preferred: Color, bg: Color, tokens: &GeistTokens) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal) {
        tokens.fg
    } else if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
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

pub fn date_picker_trigger_style(tokens: &GeistTokens) -> Style {
    calendar_control_style(tokens, "date_picker", TextAlign::Left, 2.0)
}

pub fn date_picker_trigger_part(
    picker: &DatePicker,
    trigger_id: NodeId,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label: Cow<'static, str> = if placeholder.is_empty() {
        Cow::Borrowed("Date")
    } else {
        Cow::Owned(placeholder.to_owned())
    };
    build_trigger_part(picker, trigger_id, label, None, placeholder, layout, tokens)
}

pub fn date_picker_trigger_part_labelled(
    picker: &DatePicker,
    label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    build_trigger_part(
        picker,
        picker.trigger_id(),
        label,
        labelled_by,
        placeholder,
        layout,
        tokens,
    )
}

fn build_trigger_part(
    picker: &DatePicker,
    trigger_id: NodeId,
    label: impl Into<Cow<'static, str>>,
    labelled_by: Option<NodeId>,
    placeholder: &str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = picker.is_disabled();
    let open = picker.is_open() && !disabled;
    let pressed = picker.is_trigger_pressed() && !disabled;
    let mut semantics = picker.trigger_semantics(label, Rect::default());
    semantics.id = trigger_id;
    if let Some(label_id) = labelled_by {
        semantics = semantics.with_labelled_by([label_id]);
    }

    let val = picker.formatted_value();
    let has_value = !val.is_empty();
    let display_text = if has_value {
        val
    } else {
        placeholder.to_owned()
    };

    let style = date_picker_trigger_style(tokens);
    let style_for_paint = style.clone();
    let tokens_for_paint = tokens.clone();
    let cal_icon = Some(LucideIcon::Calendar.icon());
    let chevron = Some(disclosure_icon(open).icon());
    let base_label_style = base_text_style(tokens, tokens.fg);

    PartSpec::new(trigger_id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, open)
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let resolved = style_for_paint.resolve(state);
            let bg = match resolved.background {
                Some(Background::Solid(color)) => color,
                _ => tokens_for_paint.surface_elevated,
            };
            let text_color = if is_disabled {
                tokens_for_paint.fg_disabled
            } else if has_value {
                resolved
                    .text_color
                    .map_or(tokens_for_paint.fg, |(r, g, b)| Color::from_rgb8(r, g, b))
            } else {
                verified_fg(tokens_for_paint.fg_muted, bg, &tokens_for_paint)
            };
            let icon_color = if is_disabled {
                tokens_for_paint.fg_disabled
            } else {
                verified_fg(tokens_for_paint.fg_muted, bg, &tokens_for_paint)
            };

            let pad = f64::from(tokens_for_paint.pad_x);
            let gap = f64::from(tokens_for_paint.gap);
            let icon_sz = f64::from(tokens_for_paint.icon_size.min(tokens_for_paint.ctrl_height));
            let avail_w = (rect.width - 2.0 * pad).max(0.0);
            let slot_sz = icon_sz.min(rect.height).min(avail_w);
            let icon_y = rect.y + (rect.height - slot_sz) * 0.5;

            if slot_sz > 0.0
                && let Some(icon) = &cal_icon
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + pad,
                        y: icon_y,
                        width: slot_sz,
                        height: slot_sz,
                    },
                    icon.clone(),
                    icon_color,
                );
            }

            if slot_sz > 0.0
                && avail_w >= 2.0 * slot_sz
                && let Some(icon) = &chevron
            {
                cx.draw_svg(
                    Rect {
                        x: rect.x + rect.width - pad - slot_sz,
                        y: icon_y,
                        width: slot_sz,
                        height: slot_sz,
                    },
                    icon.clone(),
                    icon_color,
                );
            }

            let text_x = rect.x + pad + slot_sz + gap;
            let text_right = rect.x + rect.width - pad - slot_sz - gap;
            let text_w = (text_right - text_x).max(0.0);
            let label_h = f64::from(tokens_for_paint.line_height).min(rect.height);
            if text_w > 0.0 && label_h > 0.0 && !display_text.is_empty() {
                let text_style = TextStyle {
                    rgb: GeistTokens::rgb(text_color),
                    overflow: TextOverflow::Ellipsis,
                    ..resolved_text_style(base_label_style, &resolved)
                };
                cx.draw_text_aligned(
                    Rect {
                        x: text_x,
                        y: rect.y + (rect.height - label_h) * 0.5,
                        width: text_w,
                        height: label_h,
                    },
                    Cow::Owned(display_text.clone()),
                    text_style,
                    TextAlign::Left,
                );
            }
        })
}

pub fn measure_date_picker_trigger_width(
    placeholder: &str,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let style = date_picker_trigger_style(tokens);
    let base_style = base_text_style(tokens, tokens.fg);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);

    let text_width = [placeholder, "8888-88-88", "2026-12-30"]
        .into_iter()
        .flat_map(|sample| {
            [
                PartStateFlags::NONE,
                PartStateFlags::HOVER,
                PartStateFlags::PRESSED,
                PartStateFlags::OPEN,
                PartStateFlags::DISABLED,
            ]
            .into_iter()
            .map(move |flags| (sample, flags))
        })
        .map(|(sample, flags)| {
            let resolved = style.resolve(&PartState::new().with_flag(flags, true));
            let text_style = resolved_text_style(base_style, &resolved);
            let metrics =
                engine.measure_text_aligned(sample, text_style, TextAlign::Left, None, scale);
            (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
        })
        .fold(0.0, f64::max);

    let pad = f64::from(tokens.pad_x);
    let gap = f64::from(tokens.gap);
    let icon_sz = f64::from(tokens.icon_size.min(tokens.ctrl_height));
    (pad + icon_sz + gap + text_width + gap + icon_sz + pad).ceil()
}

#[allow(clippy::too_many_arguments)]
pub fn mount_date_picker_popup(
    tree: &mut UnstyledTree,
    picker: &DatePicker,
    ids: CalendarIds,
    prev_btn: &Button,
    next_btn: &Button,
    anchor: Rect,
    viewport: Size,
    tokens: &GeistTokens,
) -> Option<Rect> {
    let bounds = picker
        .compute_popup_rect(anchor, calendar_size(tokens), viewport)
        .rect;
    mount_date_picker_popup_in_viewport(
        tree,
        picker,
        ids,
        prev_btn,
        next_btn,
        bounds,
        Point::default(),
        tokens,
    )
}

/// Mount the calendar at fitted bounds, clipping its scrolled content to the viewport.
#[allow(clippy::too_many_arguments)]
pub fn mount_date_picker_popup_in_viewport(
    tree: &mut UnstyledTree,
    picker: &DatePicker,
    ids: CalendarIds,
    prev_btn: &Button,
    next_btn: &Button,
    bounds: Rect,
    scroll_offset: Point,
    tokens: &GeistTokens,
) -> Option<Rect> {
    if !picker.is_open() || bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }

    mount_calendar_dialog(
        tree,
        SemanticsNode::new(picker.popup_id(), Role::Dialog, "Calendar"),
        picker.calendar(),
        ids,
        prev_btn,
        next_btn,
        bounds,
        scroll_offset,
        picker.calendar().selected_range(),
        tokens,
    );

    Some(bounds)
}
