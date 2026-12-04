//! Neutral Stepper recipe — multi-step wizard indicators (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add stepper`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::icons::LucideIcon;
use super::tokens::GeistTokens;

fn contrast_fg(bg: Color, tokens: &GeistTokens) -> Color {
    if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
    } else {
        tokens.fg
    }
}

fn step_badge_size(height: f64, tokens: &GeistTokens) -> f64 {
    let target = (f64::from(tokens.icon_size) + 2.0).max(18.0);
    target.min((height - 4.0).max(0.0)).max(0.0)
}

pub fn stepper_item_style(tokens: &GeistTokens) -> Style {
    tokens.part("stepper").unwrap_or_else(|| {
        tokens
            .interactive_style()
            .when(
                PartStateFlags::SELECTED,
                BoxStyle::new().bg(tokens.surface_active),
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
                    ),
            )
    })
}

pub fn stepper_navigation_part(stepper: &Stepper, label: impl Into<Cow<'static, str>>) -> PartSpec {
    PartSpec::new(stepper.nav_id()).semantics(stepper.navigation_semantics(label, Rect::default()))
}

pub fn stepper_item_part(
    stepper: &Stepper,
    index: usize,
    step: &StepItem,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let active = stepper.active_index() == index;
    let enterable = !step.disabled && stepper.can_enter(index);
    let disabled = !enterable;
    let invalid = step.status == StepStatus::Error;
    let pressed = stepper.is_step_pressed(step.id);
    let status = step.status;

    let semantics = stepper
        .step_semantics(index, Rect::default())
        .filter(|node| node.id == step.id)
        .unwrap_or_else(|| {
            let status_txt = match status {
                StepStatus::Upcoming => "upcoming",
                StepStatus::Active => "current",
                StepStatus::Completed => "completed",
                StepStatus::Error => "error",
            };
            let mut node = SemanticsNode::new(step.id, Role::Button, step.title.clone())
                .with_disabled(disabled)
                .with_current_step(active)
                .with_pos_in_set(index + 1)
                .with_set_size(stepper.steps().len().max(index + 1))
                .with_value_text(status_txt);
            if invalid {
                node = node.with_invalid(InvalidState::True);
            }
            node
        });

    let style = stepper_item_style(tokens);
    let style_for_paint = style.clone();
    let t = tokens.clone();
    let title = step.title.clone();
    let step_num: Cow<'static, str> = match index + 1 {
        1 => Cow::Borrowed("1"),
        2 => Cow::Borrowed("2"),
        3 => Cow::Borrowed("3"),
        4 => Cow::Borrowed("4"),
        5 => Cow::Borrowed("5"),
        6 => Cow::Borrowed("6"),
        7 => Cow::Borrowed("7"),
        8 => Cow::Borrowed("8"),
        9 => Cow::Borrowed("9"),
        n => Cow::Owned(n.to_string()),
    };
    let checkmark = Some(LucideIcon::Check.icon());

    PartSpec::new(step.id)
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::SELECTED, active)
                .with_flag(PartStateFlags::PRESSED, pressed)
                .with_flag(PartStateFlags::DISABLED, disabled)
                .with_flag(PartStateFlags::INVALID, invalid),
        )
        .semantics(semantics)
        .style(style)
        .render_slot(move |cx, rect, state| {
            let is_disabled = disabled || state.is_disabled();
            let pad = f64::from(t.pad_x);
            let gap = f64::from(t.gap);
            let available = (rect.width - 2.0 * pad).max(0.0);
            let badge_sz = step_badge_size(rect.height, &t).min(available);
            let badge_rect = Rect {
                x: rect.x + pad,
                y: rect.y + (rect.height - badge_sz) * 0.5,
                width: badge_sz,
                height: badge_sz,
            };
            let badge_rad = (badge_sz * 0.5) as f32;
            let badge_font_sz = (t.font_size - 1.0).max(10.0);
            let badge_text = |color: Color, bold: bool| {
                TextStyle::new(badge_font_sz, GeistTokens::rgb(color))
                    .bold(bold)
                    .line_height(1.0)
            };

            if badge_sz > 0.0 {
                match status {
                    StepStatus::Completed => {
                        let fill = if is_disabled {
                            t.border_disabled
                        } else {
                            t.primary_bg
                        };
                        let mark = if is_disabled {
                            t.fg_disabled
                        } else {
                            t.primary_fg
                        };
                        cx.fill_rounded_rect(badge_rect, badge_rad, fill);
                        let mark_sz = (badge_sz - 4.0).max(8.0).min(badge_sz);
                        let mark_rect = Rect {
                            x: badge_rect.x + (badge_sz - mark_sz) * 0.5,
                            y: badge_rect.y + (badge_sz - mark_sz) * 0.5,
                            width: mark_sz,
                            height: mark_sz,
                        };
                        if let Some(icon) = &checkmark {
                            cx.draw_svg(mark_rect, icon.clone(), mark);
                        }
                    }
                    StepStatus::Error => {
                        let fill = if is_disabled {
                            t.border_disabled
                        } else {
                            t.danger
                        };
                        let mark = if is_disabled {
                            t.fg_disabled
                        } else {
                            contrast_fg(t.danger, &t)
                        };
                        cx.fill_rounded_rect(badge_rect, badge_rad, fill);
                        cx.draw_text_centered_cow(badge_rect, "!", badge_text(mark, true));
                    }
                    StepStatus::Active => {
                        let fill = if is_disabled {
                            t.border_disabled
                        } else {
                            t.primary_bg
                        };
                        let num_color = if is_disabled {
                            t.fg_disabled
                        } else {
                            t.primary_fg
                        };
                        cx.fill_rounded_rect(badge_rect, badge_rad, fill);
                        cx.draw_text_centered_cow(
                            badge_rect,
                            step_num.clone(),
                            badge_text(num_color, true),
                        );
                    }
                    StepStatus::Upcoming => {
                        let well = if is_disabled {
                            t.surface_disabled
                        } else {
                            t.surface
                        };
                        let ring_color = if is_disabled {
                            t.border_disabled
                        } else {
                            t.fg_muted
                        };
                        let num_color = if is_disabled { t.fg_disabled } else { t.fg };
                        cx.fill_rounded_rect(badge_rect, badge_rad, well);
                        cx.stroke_rounded_rect(badge_rect, badge_rad, 1.5, ring_color);
                        cx.draw_text_centered_cow(
                            badge_rect,
                            step_num.clone(),
                            badge_text(num_color, false),
                        );
                    }
                }
            }

            let label_h = f64::from(t.line_height).min(rect.height);
            let label_x = badge_rect.x + badge_sz + gap;
            let label_w = (rect.x + rect.width - pad - label_x).max(0.0);
            if label_w > 0.0 && !title.is_empty() {
                let resolved = style_for_paint.resolve(state);
                let base = t.control_text(t.fg);
                let label_style = TextStyle {
                    size: resolved.font_size.unwrap_or(base.size),
                    bold: resolved.font_bold.unwrap_or(base.bold),
                    family: resolved.font_family.unwrap_or(base.family),
                    weight: resolved.font_weight.or(base.weight),
                    italic: resolved.font_italic.unwrap_or(base.italic),
                    rgb: if is_disabled {
                        GeistTokens::rgb(t.fg_disabled)
                    } else {
                        resolved.text_color.unwrap_or(GeistTokens::rgb(t.fg))
                    },
                    overflow: TextOverflow::Ellipsis,
                    ..base
                };
                cx.draw_text_left(
                    Rect {
                        x: label_x,
                        y: rect.y + (rect.height - label_h) * 0.5,
                        width: label_w,
                        height: label_h,
                    },
                    &title,
                    label_style,
                );
            }
        })
}

pub fn measure_stepper_step_widths(
    stepper: &Stepper,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> Vec<f64> {
    let style = stepper_item_style(tokens);
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let badge_sz = step_badge_size(f64::from(tokens.ctrl_height), tokens);
    let gap = f64::from(tokens.gap);
    let pad = f64::from(tokens.pad_x);
    let base = tokens.control_text(tokens.fg);

    stepper
        .steps()
        .iter()
        .map(|step| {
            let max_label_w = [PartStateFlags::NONE, PartStateFlags::SELECTED]
                .into_iter()
                .map(|flags| {
                    let resolved = style.resolve(&PartState::new().with_flag(flags, true));
                    let text = TextStyle {
                        size: resolved.font_size.unwrap_or(base.size),
                        bold: resolved.font_bold.unwrap_or(false),
                        family: resolved.font_family.unwrap_or(base.family),
                        weight: resolved.font_weight.or(base.weight),
                        italic: resolved.font_italic.unwrap_or(base.italic),
                        ..base
                    };
                    let metrics = engine.measure_text_aligned(
                        &step.title,
                        text,
                        TextAlign::Left,
                        None,
                        scale,
                    );
                    (f64::from(metrics.width) * pixel_scale).ceil() / pixel_scale
                })
                .fold(0.0, f64::max);
            let content = if step.title.is_empty() {
                badge_sz
            } else {
                badge_sz + gap + max_label_w
            };
            (content + 2.0 * pad).ceil()
        })
        .collect()
}

pub fn mount_stepper(
    tree: &mut UnstyledTree,
    stepper: &Stepper,
    label: impl Into<Cow<'static, str>>,
    origin: Point,
    step_widths: &[f64],
    tokens: &GeistTokens,
) -> Rect {
    let steps = stepper.steps();
    if steps.is_empty() {
        let rect = Rect {
            x: origin.x,
            y: origin.y,
            width: 0.0,
            height: 0.0,
        };
        tree.add_overlay(stepper_navigation_part(stepper, label).z_index(1), rect);
        return rect;
    }

    let step_h = f64::from(tokens.ctrl_height);
    let default_w = (step_h * 3.0).max(96.0);
    let widths: Vec<f64> = (0..steps.len())
        .map(|i| step_widths.get(i).copied().unwrap_or(default_w))
        .collect();

    let mut step_rects = Vec::with_capacity(steps.len());
    let mut connectors = Vec::with_capacity(steps.len().saturating_sub(1));
    let nav_rect = match stepper.orientation() {
        Orientation::Horizontal => {
            let connector_len = (f64::from(tokens.gap) * 2.5).max(16.0);
            let inset = 2.0;
            let mut x = origin.x;
            for (i, &w) in widths.iter().enumerate() {
                let rect = Rect {
                    x,
                    y: origin.y,
                    width: w,
                    height: step_h,
                };
                step_rects.push(rect);
                if i + 1 < steps.len() {
                    let line_rect = Rect {
                        x: x + w + inset,
                        y: origin.y + (step_h - 2.0) * 0.5,
                        width: (connector_len - 2.0 * inset).max(0.0),
                        height: 2.0,
                    };
                    let color = if steps[i].status == StepStatus::Completed {
                        tokens.primary_bg
                    } else {
                        tokens.border_active
                    };
                    connectors.push((line_rect, color));
                }
                x += w + connector_len;
            }
            let total_w =
                widths.iter().sum::<f64>() + (steps.len().saturating_sub(1) as f64) * connector_len;
            Rect {
                x: origin.x,
                y: origin.y,
                width: total_w,
                height: step_h,
            }
        }
        Orientation::Vertical => {
            let connector_len = (f64::from(tokens.gap) * 2.0).max(12.0);
            let inset = 2.0;
            let badge_sz = step_badge_size(step_h, tokens);
            let rail_x = origin.x + f64::from(tokens.pad_x) + badge_sz * 0.5 - 1.0;
            let mut y = origin.y;
            for (i, &w) in widths.iter().enumerate() {
                let rect = Rect {
                    x: origin.x,
                    y,
                    width: w,
                    height: step_h,
                };
                step_rects.push(rect);
                if i + 1 < steps.len() {
                    let line_rect = Rect {
                        x: rail_x,
                        y: y + step_h + inset,
                        width: 2.0,
                        height: (connector_len - 2.0 * inset).max(0.0),
                    };
                    let color = if steps[i].status == StepStatus::Completed {
                        tokens.primary_bg
                    } else {
                        tokens.border_active
                    };
                    connectors.push((line_rect, color));
                }
                y += step_h + connector_len;
            }
            let max_w = widths.iter().copied().fold(0.0_f64, f64::max);
            let total_h = steps.len() as f64 * step_h
                + (steps.len().saturating_sub(1) as f64) * connector_len;
            Rect {
                x: origin.x,
                y: origin.y,
                width: max_w,
                height: total_h,
            }
        }
    };

    let nav_part = stepper_navigation_part(stepper, label)
        .z_index(1)
        .render_slot(move |cx, _, _| {
            for &(rect, color) in &connectors {
                if rect.width > 0.0 && rect.height > 0.0 {
                    cx.fill_rounded_rect(rect, 1.0, color);
                }
            }
        });
    tree.add_overlay(nav_part, nav_rect);

    for (i, (step, step_rect)) in steps.iter().zip(step_rects).enumerate() {
        let layout = tokens.control_layout(step_rect.width as f32);
        tree.add_overlay_child(
            stepper.nav_id(),
            stepper_item_part(stepper, i, step, layout, tokens),
            step_rect,
        );
    }

    nav_rect
}
