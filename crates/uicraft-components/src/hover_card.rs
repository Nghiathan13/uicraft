//! Neutral HoverCard recipe with a scrollable body and fixed action.
//! Installed via `uicraft add hover-card`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

/// Panel surface style (`[parts.hover_card]` -> `[parts.dialog]`).
pub fn hover_card_panel_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("hover_card", ThemeRole::Overlay);
    let resolved = base.resolve(&PartState::new());
    if resolved.text_color.is_some() {
        base
    } else {
        base.base(resolved.text(
            resolved.font_size.unwrap_or(tokens.font_size + 2.0),
            resolved.font_bold.unwrap_or(true),
            GeistTokens::rgb(tokens.fg),
        ))
    }
}

/// Token-derived circular monogram badge colors `(bg, fg, border)` meeting WCAG 2.2 AA contrast.
pub fn hover_card_monogram_colors(tokens: &GeistTokens, panel_bg: Color) -> (Color, Color, Color) {
    let bg = if tokens.surface_hover != panel_bg {
        tokens.surface_hover
    } else {
        tokens.surface_elevated
    };
    let fg = if contrast_ratio(tokens.fg, bg) >= contrast_ratio(tokens.primary_fg, bg) {
        tokens.fg
    } else {
        tokens.primary_fg
    };
    let border = [tokens.border_active, tokens.fg_muted, tokens.fg]
        .into_iter()
        .find(|&candidate| meets_wcag(candidate, panel_bg, WcagLevel::UiComponent))
        .unwrap_or(tokens.fg);
    (bg, fg, border)
}

/// Primary action button style (`[parts.hover_card_action]` -> WCAG-AA verified primary tokens).
pub fn hover_card_action_style(tokens: &GeistTokens) -> Style {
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
    tokens.themed_only("hover_card_action", default)
}

/// Trigger button part wired with `HoverCard` + `Button` state (`OPEN`/`PRESSED`/`DISABLED`)
/// and WAI-ARIA `expanded`/`controls` semantics.
pub fn hover_card_trigger_part(
    card: &HoverCard,
    trigger: &Button,
    label: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = label.into();
    let disabled = card.is_disabled() || trigger.is_disabled();
    PartSpec::new(card.trigger_id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, card.is_open())
                .with_flag(PartStateFlags::PRESSED, trigger.is_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label.clone())
        .semantics(
            card.trigger_semantics_node(label, Rect::default())
                .with_disabled(disabled),
        )
        .style(tokens.role_style(ThemeRole::Control))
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

fn estimate_wrapped_lines(text: &str, max_width: f32, font_size: f32) -> usize {
    if text.is_empty() {
        return 1;
    }
    let usable = (max_width * 0.90).max(font_size);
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

#[derive(Debug, Clone, Copy, Default)]
pub struct HoverCardContentHeights {
    pub viewport: f64,
    pub content: f64,
}

/// Mounts an anchored non-modal `HoverCard` surface (`z_index(26)`) positioned via
/// [`HoverCard::compute_popup_rect`] with circular monogram badge, heading, handle subtitle,
/// wrapped description, and a fixed action button. Apply the returned heights to
/// [`HoverCard::set_content_heights`] to enable scrolling when the body overflows.
#[allow(clippy::too_many_arguments)]
pub fn mount_hover_card(
    tree: &mut UnstyledTree,
    card: &HoverCard,
    title_id: NodeId,
    description_id: NodeId,
    action: &Button,
    monogram: impl Into<Cow<'static, str>>,
    title: impl Into<Cow<'static, str>>,
    handle: impl Into<Cow<'static, str>>,
    description: impl Into<Cow<'static, str>>,
    action_label: impl Into<Cow<'static, str>>,
    anchor: Rect,
    preferred_width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) -> HoverCardContentHeights {
    if !card.is_open() {
        return HoverCardContentHeights::default();
    }

    let monogram: Cow<'static, str> = monogram.into();
    let title: Cow<'static, str> = title.into();
    let handle: Cow<'static, str> = handle.into();
    let description: Cow<'static, str> = description.into();
    let action_label: Cow<'static, str> = action_label.into();

    let gap = f64::from(tokens.gap);
    let vp_pad = 12.0;

    let panel_style = hover_card_panel_style(tokens);
    let resolved_panel = panel_style.resolve(&PartState::new());
    let panel_bg = match resolved_panel.background {
        Some(Background::Solid(color)) => color,
        _ => tokens.surface,
    };
    let custom_hover_card = tokens.part("hover_card").is_some();
    let title_size = if custom_hover_card {
        resolved_panel.font_size.unwrap_or(tokens.font_size + 2.0)
    } else {
        tokens.font_size + 2.0
    };
    let title_bold = if custom_hover_card {
        resolved_panel.font_bold.unwrap_or(true)
    } else {
        true
    };
    let title_lh = f64::from((tokens.line_height + 4.0).max(title_size * 1.4));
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
    let desc_style = TextStyle::new(desc_size, GeistTokens::rgb(tokens.fg_muted))
        .line_height(tokens.line_height / desc_size.max(1.0));

    let (badge_bg, badge_fg, badge_border) = hover_card_monogram_colors(tokens, panel_bg);
    let monogram_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(badge_fg))
        .bold(true)
        .weight(600)
        .line_height(tokens.line_height / tokens.font_size.max(1.0));

    let panel_w = (viewport.width - 2.0 * vp_pad).clamp(0.0, preferred_width.max(0.0));
    let padding = (2.0 * f64::from(tokens.pad_x)).min(panel_w * 0.2);
    let content_w = (panel_w - 2.0 * padding).max(0.0);
    let avatar_size = f64::from(tokens.ctrl_height).clamp(0.0, (content_w * 0.25).max(0.0));
    let header_text_w = (content_w - avatar_size - gap).max(0.0);

    let title_lines = estimate_wrapped_lines(&title, header_text_w as f32, title_size);
    let raw_title_h = title_lines as f64 * title_lh;
    let handle_lines = if handle.is_empty() {
        0
    } else {
        estimate_wrapped_lines(&handle, header_text_w as f32, desc_size)
    };
    let raw_handle_h = handle_lines as f64 * desc_lh;
    let raw_header_h = (raw_title_h + raw_handle_h).max(avatar_size);

    let desc_lines = if description.is_empty() {
        0
    } else {
        estimate_wrapped_lines(&description, content_w as f32, desc_size)
    };
    let raw_desc_h = desc_lines as f64 * desc_lh;
    let desc_gap = if description.is_empty() { 0.0 } else { gap };
    let max_panel_h = (viewport.height - 2.0 * vp_pad).max(0.0);
    let preferred_padding = 2.0 * f64::from(tokens.pad_y);
    let preferred_btn_h = f64::from(tokens.ctrl_height);
    let preferred_height = raw_header_h
        + desc_gap
        + raw_desc_h
        + preferred_padding * 2.0
        + gap * 1.5
        + preferred_btn_h;
    let (vertical_padding, action_gap, desc_gap) = if preferred_height <= max_panel_h {
        (preferred_padding, gap * 1.5, desc_gap)
    } else {
        (
            (preferred_padding / 8.0).min(max_panel_h / 12.0),
            (gap * 0.5).min(max_panel_h / 12.0),
            desc_gap * 0.5,
        )
    };
    let content_height = raw_header_h + desc_gap + raw_desc_h;
    let btn_h = preferred_btn_h.min(max_panel_h * 0.5);
    let raw_panel_h = vertical_padding * 2.0 + content_height + action_gap + btn_h;
    let panel_h = raw_panel_h.min(max_panel_h);
    let content_size = Size {
        width: panel_w,
        height: panel_h,
    };
    let pos = card.compute_popup_rect(anchor, content_size, viewport);
    let panel_rect = pos.rect;

    let action_id = action.id();
    let Some(sem) = card.semantics_node_labelled(
        title_id,
        description_id,
        panel_rect,
        [title_id, description_id, action_id],
    ) else {
        return HoverCardContentHeights::default();
    };

    let btn_y = panel_rect.y + panel_rect.height - btn_h - vertical_padding;
    let body_y = panel_rect.y + vertical_padding;
    let body_height = (btn_y - action_gap - body_y).max(0.0);
    let offset = card
        .content_scroll_offset()
        .min((content_height - body_height).max(0.0));
    let header_y = body_y - offset;
    let header_text_x = panel_rect.x + padding + avatar_size + gap;
    let visible_bounds = |rect: Rect| {
        let body_end = body_y + body_height;
        let y = rect.y.clamp(body_y, body_end);
        Rect {
            y,
            height: (body_end.min(rect.y + rect.height) - y).max(0.0),
            ..rect
        }
    };

    let slot_monogram = monogram;
    let slot_handle = handle;
    tree.add_overlay(
        PartSpec::new(card.card_id())
            .z_index(26)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(sem)
            .style(panel_style)
            .render_slot(move |cx, rect, _| {
                let body_y = rect.y + vertical_padding;
                let header_y = body_y - offset;
                cx.push_clip(Rect {
                    y: body_y,
                    height: body_height,
                    ..rect
                });
                if avatar_size > 0.0 {
                    let avatar_rect = Rect {
                        x: rect.x + padding,
                        y: header_y + (raw_header_h - avatar_size) * 0.5,
                        width: avatar_size,
                        height: avatar_size,
                    };
                    let avatar_radius = (avatar_size as f32) * 0.5;
                    cx.fill_rounded_rect(avatar_rect, avatar_radius, badge_bg);
                    cx.stroke_rounded_rect(avatar_rect, avatar_radius, 1.0, badge_border);
                    if !slot_monogram.is_empty() {
                        cx.draw_text_centered_cow(
                            avatar_rect,
                            slot_monogram.clone(),
                            monogram_style,
                        );
                    }
                }
                if !slot_handle.is_empty() && header_text_w > 0.0 {
                    let handle_rect = Rect {
                        x: rect.x + padding + avatar_size + gap,
                        y: header_y + raw_title_h,
                        width: header_text_w,
                        height: raw_handle_h,
                    };
                    cx.push_clip(handle_rect);
                    cx.draw_text_left_cow(handle_rect, slot_handle.clone(), desc_style);
                    cx.pop_clip();
                }
                cx.pop_clip();
            }),
        panel_rect,
    );

    let title_rect = Rect {
        x: header_text_x,
        y: header_y,
        width: header_text_w,
        height: raw_title_h,
    };
    let title_bounds = visible_bounds(title_rect);
    let title_offset = title_rect.y - title_bounds.y;
    let title_draw = title.clone();
    tree.add_overlay_child(
        card.card_id(),
        PartSpec::new(title_id)
            .z_index(27)
            .semantics(SemanticsNode::new(title_id, Role::Heading, title).with_level(2))
            .render_slot(move |cx, rect, _| {
                if rect.width > 0.0 && rect.height > 0.0 && !title_draw.is_empty() {
                    cx.push_clip(rect);
                    cx.draw_text_left_cow(
                        Rect {
                            y: rect.y + title_offset,
                            height: raw_title_h,
                            ..rect
                        },
                        title_draw.clone(),
                        title_style,
                    );
                    cx.pop_clip();
                }
            }),
        title_bounds,
    );

    let desc_rect = Rect {
        x: panel_rect.x + padding,
        y: header_y + raw_header_h + desc_gap,
        width: content_w,
        height: raw_desc_h,
    };
    let desc_bounds = visible_bounds(desc_rect);
    let desc_offset = desc_rect.y - desc_bounds.y;
    let desc_draw = description.clone();
    tree.add_overlay_child(
        card.card_id(),
        PartSpec::new(description_id)
            .z_index(27)
            .semantics(SemanticsNode::new(description_id, Role::Label, description))
            .render_slot(move |cx, rect, _| {
                if rect.width > 0.0 && rect.height > 0.0 && !desc_draw.is_empty() {
                    cx.push_clip(rect);
                    cx.draw_text_left_cow(
                        Rect {
                            y: rect.y + desc_offset,
                            height: raw_desc_h,
                            ..rect
                        },
                        desc_draw.clone(),
                        desc_style,
                    );
                    cx.pop_clip();
                }
            }),
        desc_bounds,
    );

    let label_w = estimate_text_width(&action_label, tokens.font_size);
    let ideal_btn_w = f64::from((label_w * 1.15 + 2.0 * tokens.pad_x + 16.0).ceil()).max(96.0);
    let btn_w = ideal_btn_w.min(content_w);
    let action_rect = Rect {
        x: panel_rect.x + panel_rect.width - btn_w - padding,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };
    let disabled = action.is_disabled();
    let action_part = PartSpec::new(action_id)
        .z_index(27)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::PRESSED, action.is_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(action_label.clone())
        .semantics(action.semantics_node(action_label, Rect::default()))
        .style(hover_card_action_style(tokens));
    tree.add_overlay_child(card.card_id(), action_part, action_rect);
    HoverCardContentHeights {
        viewport: body_height,
        content: content_height,
    }
}
