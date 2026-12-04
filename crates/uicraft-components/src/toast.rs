//! Neutral Toast recipe — accessible stacked notification cards (`r=12 · font=12 · gap=8`).
//! Installed via `uicraft add toast`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

fn contrast_fg(bg: Color, tokens: &GeistTokens) -> Color {
    if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
        tokens.primary_fg
    } else {
        tokens.fg
    }
}

fn verified_fg(preferred: Color, bg: Color, tokens: &GeistTokens) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else if meets_wcag(tokens.fg, bg, WcagLevel::AaNormal) {
        tokens.fg
    } else {
        contrast_fg(bg, tokens)
    }
}

/// Panel surface style (`[parts.toast]` -> `[parts.dialog]`), ensuring `tokens.fg`
/// fallback and a `>= 3.0:1` WCAG 1.4.11 overlay border against panel & canvas.
pub fn toast_panel_style(tokens: &GeistTokens) -> Style {
    if let Some(custom) = tokens.part("toast") {
        let resolved = custom.resolve(&PartState::new());
        return if resolved.text_color.is_some() {
            custom
        } else {
            custom.base(resolved.text(
                resolved.font_size.unwrap_or(tokens.font_size),
                resolved.font_bold.unwrap_or(true),
                GeistTokens::rgb(tokens.fg),
            ))
        };
    }

    let base = tokens.role_style(ThemeRole::Overlay);
    let resolved = base.resolve(&PartState::new());
    let panel_bg = match resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let fg = resolved
        .text_color
        .unwrap_or_else(|| GeistTokens::rgb(verified_fg(tokens.fg, panel_bg, tokens)));
    base.base(resolved.bg(panel_bg).text(
        resolved.font_size.unwrap_or(tokens.font_size),
        resolved.font_bold.unwrap_or(true),
        fg,
    ))
}

/// Action button style inside a toast (`[parts.toast_action]` -> WCAG-AA verified primary tokens).
pub fn toast_action_button_style(tokens: &GeistTokens) -> Style {
    let bg = tokens.primary_bg;
    let (fg, hover_bg, pressed_bg) = tokens.primary_action_colors();
    let fg_rgb = GeistTokens::rgb(fg);
    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(bg)
                .border(1.0, bg)
                .radius(tokens.radius_ctrl)
                .text_align(TextAlign::Center)
                .text(tokens.font_size, true, fg_rgb),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(hover_bg)
                .text(tokens.font_size, true, fg_rgb),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new()
                .bg(pressed_bg)
                .text(tokens.font_size, true, fg_rgb),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring),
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
        );
    tokens.themed_only("toast_action", default)
}

/// Dismiss icon button style inside a toast (`[parts.toast_dismiss]` -> contrast-verified control).
pub fn toast_dismiss_button_style(tokens: &GeistTokens) -> Style {
    let panel_resolved = toast_panel_style(tokens).resolve(&PartState::new());
    let panel_bg = match panel_resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let rest_fg = verified_fg(tokens.fg_muted, panel_bg, tokens);
    let hover_bg = tokens.surface_hover;
    let hover_fg = verified_fg(tokens.fg, hover_bg, tokens);
    let pressed_bg = tokens.surface_pressed;
    let pressed_fg = verified_fg(tokens.fg, pressed_bg, tokens);
    let focus_fg = verified_fg(tokens.fg, panel_bg, tokens);

    let default = Style::new()
        .base(
            BoxStyle::new()
                .bg(panel_bg)
                .border(1.0, tokens.border)
                .radius(tokens.radius_ctrl)
                .text(tokens.font_size, false, GeistTokens::rgb(rest_fg)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new()
                .bg(hover_bg)
                .text(tokens.font_size, false, GeistTokens::rgb(hover_fg)),
        )
        .when(
            PartStateFlags::PRESSED,
            BoxStyle::new().bg(pressed_bg).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(pressed_fg),
            ),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 2.0, tokens.ring).text(
                tokens.font_size,
                false,
                GeistTokens::rgb(focus_fg),
            ),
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
        );
    tokens.themed_only("toast_dismiss", default)
}

fn char_width_em(ch: char) -> f32 {
    if ch == ' ' {
        0.30
    } else if matches!(
        ch,
        'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\''
    ) {
        0.38
    } else if matches!(
        ch,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | 'G' | 'O' | 'Q' | 'D'
    ) {
        0.84
    } else if ch.is_ascii_uppercase() {
        0.70
    } else if ch.is_ascii() {
        0.58
    } else if (ch as u32) >= 0x2E80 {
        1.0
    } else {
        0.65
    }
}

fn estimate_text_width(text: &str, font_size: f32) -> f32 {
    text.chars().map(char_width_em).sum::<f32>() * font_size
}

fn estimate_wrapped_lines(text: &str, max_width: f32, font_size: f32, bold: bool) -> usize {
    if text.is_empty() {
        return 0;
    }
    let ratio = if bold { 0.82 } else { 0.88 };
    let usable = (max_width * ratio).max(font_size);
    let space_w = char_width_em(' ') * font_size;
    let mut total_lines = 0usize;

    for para in text.split('\n') {
        if para.is_empty() {
            total_lines += 1;
            continue;
        }
        let mut lines = 1usize;
        let mut cur_w = 0.0_f32;
        for (idx, word) in para.split(' ').enumerate() {
            let word_w = estimate_text_width(word, font_size);
            let sep = if idx == 0 || cur_w == 0.0 {
                0.0
            } else {
                space_w
            };
            if cur_w > 0.0 && cur_w + sep + word_w > usable {
                lines += 1;
                cur_w = 0.0;
            }
            if word_w <= usable {
                cur_w += if cur_w > 0.0 { space_w } else { 0.0 } + word_w;
            } else {
                let mut w_acc = 0.0_f32;
                for ch in word.chars() {
                    let cw = char_width_em(ch) * font_size;
                    if w_acc + cw > usable && w_acc > 0.0 {
                        lines += 1;
                        w_acc = cw;
                    } else {
                        w_acc += cw;
                    }
                }
                cur_w = w_acc;
            }
        }
        total_lines += lines;
    }
    total_lines.max(1)
}

/// Mounts the bottom-right stacked toast notifications (`z_index(40)`) with tone accent bar,
/// bold title, wrapped description, optional action button, and vector `×` dismiss button.
pub fn mount_toast_stack(
    tree: &mut UnstyledTree,
    queue: &ToastQueue,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if queue.items().is_empty() {
        return;
    }

    let margin = 16.0;
    let max_w = (viewport.width - 2.0 * margin).max(0.0);
    let card_w = 340.0_f64.min(max_w);
    if card_w <= 0.0 || viewport.height <= 0.0 {
        return;
    }
    let card_x = (viewport.width - card_w - margin).clamp(0.0, (viewport.width - card_w).max(0.0));
    let gap = f64::from(tokens.gap);
    let pad_x = f64::from(tokens.pad_x) * 1.5;
    let pad_y = f64::from(tokens.pad_y) * 1.5;
    let btn_h = f64::from(tokens.ctrl_height);
    let accent_inset = 10.0;
    let accent_w = 3.0;
    let text_x_offset = (accent_inset + accent_w + gap).min(card_w * 0.25);

    let panel_style = toast_panel_style(tokens);
    let resolved_panel = panel_style.resolve(&PartState::new());
    let title_size = resolved_panel.font_size.unwrap_or(tokens.font_size);
    let title_bold = resolved_panel.font_bold.unwrap_or(true);
    let title_lh = f64::from((tokens.line_height + 2.0).max(title_size * 1.35));
    let title_style = TextStyle {
        size: title_size,
        bold: title_bold,
        rgb: resolved_panel
            .text_color
            .unwrap_or_else(|| GeistTokens::rgb(tokens.fg)),
        family: resolved_panel.font_family.unwrap_or_default(),
        weight: resolved_panel.font_weight.or(Some(600)),
        italic: resolved_panel.font_italic.unwrap_or(false),
        line_height: Some((title_lh as f32) / title_size.max(1.0)),
        ..TextStyle::default()
    };

    let desc_size = tokens.font_size;
    let desc_lh = f64::from(tokens.line_height);
    let panel_bg = match resolved_panel.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let desc_color = verified_fg(tokens.fg_muted, panel_bg, tokens);
    let desc_style = TextStyle::new(desc_size, GeistTokens::rgb(desc_color))
        .line_height(tokens.line_height / desc_size.max(1.0));

    let action_style = toast_action_button_style(tokens);
    let dismiss_style = toast_dismiss_button_style(tokens);

    let mut bottom_y = (viewport.height - margin).max(0.0);
    let max_card_h = (viewport.height - 2.0 * margin).max(0.0);

    for item in queue.items() {
        let has_dismiss = item.dismiss_id.is_some();
        let has_action = item.action_id.is_some();
        let action_label = item
            .action_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Action");

        let dismiss_sz = if has_dismiss {
            btn_h.min((card_w * 0.25).max(0.0))
        } else {
            0.0
        };
        let raw_action_w = if has_action {
            (f64::from(estimate_text_width(action_label, tokens.font_size)) * 1.15
                + 2.0 * f64::from(tokens.pad_x)
                + 8.0)
                .ceil()
                .max(48.0)
        } else {
            0.0
        };
        let action_w = if has_action {
            let max_action_w = (card_w - text_x_offset - pad_x - dismiss_sz - gap * 2.0)
                .min(card_w * 0.38)
                .max(0.0);
            raw_action_w.min(max_action_w)
        } else {
            0.0
        };

        let controls_w = match (has_action, has_dismiss) {
            (true, true) => action_w + gap + dismiss_sz,
            (true, false) => action_w,
            (false, true) => dismiss_sz,
            (false, false) => 0.0,
        };
        let right_reserved = pad_x
            + if controls_w > 0.0 {
                gap + controls_w
            } else {
                0.0
            };
        let text_w = (card_w - text_x_offset - right_reserved).max(0.0);

        let title_lines =
            estimate_wrapped_lines(&item.title, text_w as f32, title_size, title_bold);
        let title_h = title_lines as f64 * title_lh;
        let desc_str = item.description.as_deref().map(str::trim).unwrap_or("");
        let desc_lines = estimate_wrapped_lines(desc_str, text_w as f32, desc_size, false);
        let desc_h = desc_lines as f64 * desc_lh;
        let desc_gap = if title_lines > 0 && desc_lines > 0 {
            2.0
        } else {
            0.0
        };
        let text_block_h = title_h + desc_gap + desc_h;
        let controls_h = if has_action || has_dismiss {
            btn_h
        } else {
            0.0
        };
        let content_h = text_block_h.max(controls_h).max(title_lh);
        let raw_card_h = (pad_y * 2.0 + content_h).max(44.0);
        let card_h = raw_card_h.min(max_card_h);

        let card_y = (bottom_y - card_h)
            .max(margin)
            .min((viewport.height - card_h).max(0.0));
        let card_rect = Rect {
            x: card_x,
            y: card_y,
            width: card_w,
            height: card_h,
        };
        bottom_y = (card_y - gap).max(0.0);

        let sem = queue.toast_semantics_node(item, card_rect);
        let accent_color = match item.tone {
            ToastTone::Error => tokens.danger,
            ToastTone::Info | ToastTone::Success => tokens.primary_bg,
        };
        let title_owned = item.title.clone();
        let desc_owned = desc_str.to_owned();

        tree.add_overlay(
            PartSpec::new(item.id)
                .z_index(40)
                .interactive(true)
                .cursor(CursorIcon::Default)
                .semantics(sem)
                .style(panel_style.clone())
                .render_slot(move |cx, rect, _| {
                    let bar_h = (rect.height - 2.0 * pad_y).max(12.0).min(rect.height);
                    let bar_rect = Rect {
                        x: rect.x + accent_inset,
                        y: rect.y + (rect.height - bar_h) * 0.5,
                        width: accent_w,
                        height: bar_h,
                    };
                    if bar_rect.width > 0.0 && bar_rect.height > 0.0 {
                        cx.fill_rounded_rect(bar_rect, 1.5, accent_color);
                    }

                    let text_y0 = rect.y + ((rect.height - text_block_h) * 0.5).max(pad_y * 0.5);
                    if text_w > 0.0 && !title_owned.is_empty() && title_h > 0.0 {
                        let avail_title_h = (rect.y + rect.height - text_y0).max(0.0);
                        let title_rect = Rect {
                            x: rect.x + text_x_offset,
                            y: text_y0,
                            width: text_w,
                            height: title_h.min(avail_title_h),
                        };
                        if title_rect.height > 0.0 {
                            cx.push_clip(title_rect);
                            cx.draw_text_left(title_rect, &title_owned, title_style);
                            cx.pop_clip();
                        }
                    }
                    if text_w > 0.0 && !desc_owned.is_empty() && desc_h > 0.0 {
                        let desc_y = text_y0 + title_h + desc_gap;
                        let avail_desc_h = (rect.y + rect.height - desc_y).max(0.0);
                        let desc_rect = Rect {
                            x: rect.x + text_x_offset,
                            y: desc_y,
                            width: text_w,
                            height: desc_h.min(avail_desc_h),
                        };
                        if desc_rect.height > 0.0 {
                            cx.push_clip(desc_rect);
                            cx.draw_text_left(desc_rect, &desc_owned, desc_style);
                            cx.pop_clip();
                        }
                    }
                }),
            card_rect,
        );

        let right_edge = card_rect.x + card_rect.width - pad_x;
        let dismiss_x = right_edge - dismiss_sz;

        if let Some(action_id) = item.action_id {
            let action_x = if has_dismiss {
                dismiss_x - gap - action_w
            } else {
                right_edge - action_w
            };
            let action_h = btn_h.min((card_rect.height - 8.0).max(0.0));
            let action_rect = Rect {
                x: action_x.max(card_rect.x + text_x_offset),
                y: card_rect.y + (card_rect.height - action_h) * 0.5,
                width: action_w,
                height: action_h,
            };
            let label_owned = action_label.to_owned();
            tree.add_overlay_child(
                item.id,
                PartSpec::new(action_id)
                    .z_index(41)
                    .interactive(true)
                    .cursor(CursorIcon::Pointer)
                    .state(
                        PartState::new()
                            .with_flag(PartStateFlags::PRESSED, queue.is_button_pressed(action_id)),
                    )
                    .text(label_owned.clone())
                    .semantics(SemanticsNode::new(action_id, Role::Button, label_owned))
                    .style(action_style.clone()),
                action_rect,
            );
        }

        if let Some(dismiss_id) = item.dismiss_id {
            let d_h = dismiss_sz.min((card_rect.height - 8.0).max(0.0));
            let dismiss_rect = Rect {
                x: dismiss_x.max(card_rect.x + text_x_offset),
                y: card_rect.y + (card_rect.height - d_h) * 0.5,
                width: dismiss_sz,
                height: d_h,
            };
            let dismiss_style_for_paint = dismiss_style.clone();
            let fallback_fg = tokens.fg;
            let icon_limit = f64::from(tokens.icon_size) - 4.0;
            tree.add_overlay_child(
                item.id,
                PartSpec::new(dismiss_id)
                    .z_index(41)
                    .interactive(true)
                    .cursor(CursorIcon::Pointer)
                    .state(
                        PartState::new().with_flag(
                            PartStateFlags::PRESSED,
                            queue.is_button_pressed(dismiss_id),
                        ),
                    )
                    .semantics(SemanticsNode::new(
                        dismiss_id,
                        Role::Button,
                        "Dismiss notification",
                    ))
                    .style(dismiss_style.clone())
                    .render_slot(move |cx, rect, state| {
                        let resolved = dismiss_style_for_paint.resolve(state);
                        let icon_color = resolved
                            .text_color
                            .map(|(r, g, b)| Color::from_rgb8(r, g, b))
                            .unwrap_or(fallback_fg);
                        let sz =
                            icon_limit.clamp(8.0, (rect.width.min(rect.height) - 8.0).max(8.0));
                        let cx0 = (rect.x + rect.width * 0.5) as f32;
                        let cy0 = (rect.y + rect.height * 0.5) as f32;
                        let half = (sz * 0.5) as f32;
                        let mut pb = VectorPath::builder();
                        pb.move_to(cx0 - half, cy0 - half);
                        pb.line_to(cx0 + half, cy0 + half);
                        pb.move_to(cx0 + half, cy0 - half);
                        pb.line_to(cx0 - half, cy0 + half);
                        cx.stroke_path(
                            pb.build(),
                            StrokeStyle::new(1.5).with_cap(LineCap::Round),
                            icon_color,
                        );
                    }),
                dismiss_rect,
            );
        }
    }
}
