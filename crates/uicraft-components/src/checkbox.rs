//! Neutral Checkbox recipe — `h=32 · font=12 · lh=16 · pad=8x8 · r=8 · icon=16 · gap=8`.
//! Installed via `uicraft add checkbox`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::GeistTokens;

pub fn checkbox_style(tokens: &GeistTokens) -> Style {
    tokens
        .part("checkbox")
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

/// Natural width for a checkbox control: `pad_x + indicator + gap + label + pad_x`.
pub fn measure_checkbox_width(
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

pub fn checkbox_part(
    checkbox: &Checkbox,
    label: &'static str,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let disabled = checkbox.is_disabled();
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
    let unchecked_border = tokens.fg_muted;
    let disabled_fill = tokens.border_disabled;
    let checkmark = Some(LucideIcon::Check.icon());

    PartSpec::new(checkbox.id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(
                    PartStateFlags::CHECKED,
                    checkbox.state() != CheckedState::Unchecked,
                )
                .with_flag(
                    PartStateFlags::INDETERMINATE,
                    checkbox.state() == CheckedState::Indeterminate,
                )
                .with_flag(PartStateFlags::PRESSED, checkbox.is_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .semantics(checkbox.semantics_node(label, Rect::default()))
        .style(checkbox_style(tokens))
        .render_slot(move |cx, rect, state| {
            let available = (rect.width - 2.0 * pad).max(0.0);
            let box_sz = box_size.min(rect.height).min(available);
            let box_rect = Rect {
                x: rect.x + pad,
                y: rect.y + (rect.height - box_sz) * 0.5,
                width: box_sz,
                height: box_sz,
            };
            let is_disabled = disabled || state.is_disabled();
            if box_sz > 0.0 {
                let box_radius = 4.0_f32.min((box_sz * 0.5) as f32);
                let is_indeterminate = state.flags.contains(PartStateFlags::INDETERMINATE);
                if is_indeterminate || state.is_checked() {
                    let fill_color = if is_disabled {
                        disabled_fill
                    } else {
                        primary_bg
                    };
                    let mark_color = if is_disabled { disabled_fg } else { primary_fg };
                    cx.fill_rounded_rect(box_rect, box_radius, fill_color);
                    if is_indeterminate {
                        let bar_w = box_sz * 0.5;
                        let bar_h = 2.0_f64.min(box_sz);
                        cx.fill_rounded_rect(
                            Rect {
                                x: box_rect.x + (box_sz - bar_w) * 0.5,
                                y: box_rect.y + (box_sz - bar_h) * 0.5,
                                width: bar_w,
                                height: bar_h,
                            },
                            (bar_h * 0.5) as f32,
                            mark_color,
                        );
                    } else if let Some(icon) = &checkmark {
                        cx.draw_svg(box_rect, icon.clone(), mark_color);
                    }
                } else {
                    if !is_disabled {
                        cx.fill_rounded_rect(box_rect, box_radius, surface);
                    }
                    let border_color = if is_disabled {
                        disabled_fill
                    } else {
                        unchecked_border
                    };
                    cx.stroke_rounded_rect(box_rect, box_radius, 1.5, border_color);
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
                        x: box_rect.x + box_sz + gap,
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
