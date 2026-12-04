//! Neutral Sheet / Drawer recipe — spring-animated edge panel (`h=32 buttons · font=12 · r=12 panel · r=8 buttons`).
//! Installed via `uicraft add sheet`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

/// Panel surface style (`[parts.sheet]` -> `[parts.dialog]`).
pub fn sheet_panel_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("sheet", ThemeRole::Overlay);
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

/// Primary action button style (`[parts.sheet_primary_action]` -> WCAG-AA verified primary tokens).
pub fn sheet_primary_action_style(tokens: &GeistTokens) -> Style {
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
    tokens.themed_only("sheet_primary_action", default)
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

/// Computes the edge-docked panel rectangle for any [`SheetSide`] from spring progress & swipe offset.
pub fn sheet_rect(sheet: &Sheet, viewport: Size, thickness: f64) -> Rect {
    let p = sheet.slide_progress().clamp(0.0, 1.0) as f64;
    let clamped = match sheet.side() {
        SheetSide::Left | SheetSide::Right => thickness.clamp(0.0, viewport.width.max(0.0)),
        SheetSide::Top | SheetSide::Bottom => thickness.clamp(0.0, viewport.height.max(0.0)),
    };
    let offset = (1.0 - p) * clamped + sheet.swipe_offset().max(0.0);
    match sheet.side() {
        SheetSide::Right => Rect {
            x: viewport.width - clamped + offset,
            y: 0.0,
            width: clamped,
            height: viewport.height.max(0.0),
        },
        SheetSide::Left => Rect {
            x: -offset,
            y: 0.0,
            width: clamped,
            height: viewport.height.max(0.0),
        },
        SheetSide::Bottom => Rect {
            x: 0.0,
            y: viewport.height - clamped + offset,
            width: viewport.width.max(0.0),
            height: clamped,
        },
        SheetSide::Top => Rect {
            x: 0.0,
            y: -offset,
            width: viewport.width.max(0.0),
            height: clamped,
        },
    }
}

/// Mounts a spring-animated edge-docked `Sheet` drawer with backdrop, heading, wrapped description,
/// `Close` button (`ThemeRole::Control`), and primary action button (`sheet_primary_action_style`).
///
/// While closing (`!sheet.is_open() && sheet.is_visible()`), the visual drawer continues sliding
/// out smoothly without modal semantics or hit-test interception.
#[allow(clippy::too_many_arguments)]
pub fn mount_sheet_overlay(
    tree: &mut UnstyledTree,
    sheet: &Sheet,
    title_id: NodeId,
    description_id: NodeId,
    close_id: NodeId,
    action_id: NodeId,
    title: &'static str,
    description: &'static str,
    close_label: &'static str,
    action_label: &'static str,
    viewport: Size,
    thickness: f64,
    tokens: &GeistTokens,
) {
    if !sheet.is_visible() {
        return;
    }

    let is_open = sheet.is_open();

    if let Some(backdrop_id) = sheet.backdrop_id() {
        let alpha = (sheet.slide_progress().clamp(0.0, 1.0) * 145.0).round() as u8;
        tree.add_overlay(
            PartSpec::new(backdrop_id)
                .z_index(20)
                .interactive(is_open)
                .cursor(CursorIcon::Default)
                .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, alpha)))),
            Rect {
                x: 0.0,
                y: 0.0,
                width: viewport.width,
                height: viewport.height,
            },
        );
    }

    let padding = 2.0 * f64::from(tokens.pad_x);
    let vertical_padding = 2.0 * f64::from(tokens.pad_y);
    let gap = f64::from(tokens.gap);
    let btn_h = f64::from(tokens.ctrl_height);

    let panel_style = sheet_panel_style(tokens);
    let resolved_panel = panel_style.resolve(&PartState::new());
    let title_size = resolved_panel.font_size.unwrap_or(tokens.font_size + 2.0);
    let title_lh = f64::from((tokens.line_height + 4.0).max(title_size * 1.4));
    let title_style = TextStyle {
        size: title_size,
        bold: resolved_panel.font_bold.unwrap_or(true),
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

    let panel_rect = sheet_rect(sheet, viewport, thickness);
    let mut panel_spec = PartSpec::new(sheet.id())
        .text_selection_scope()
        .z_index(25)
        .interactive(is_open)
        .cursor(CursorIcon::Default)
        .style(panel_style);
    if let Some(sem) = sheet.semantics_node_labelled(
        title_id,
        description_id,
        panel_rect,
        [title_id, description_id, close_id, action_id],
    ) {
        panel_spec = panel_spec.semantics(sem);
    }
    tree.add_overlay(panel_spec, panel_rect);

    let content_w = (panel_rect.width - 2.0 * padding).max(0.0);
    let btn_y = (panel_rect.y + panel_rect.height - btn_h - vertical_padding).max(panel_rect.y);

    let title_lines = estimate_wrapped_lines(title, content_w as f32, title_size);
    let raw_title_h = title_lines as f64 * title_lh;
    let title_y = panel_rect.y + vertical_padding;
    let title_h = raw_title_h.min((btn_y - gap - title_y).max(0.0));
    let title_rect = Rect {
        x: panel_rect.x + padding,
        y: title_y,
        width: content_w,
        height: title_h,
    };
    let mut title_spec = PartSpec::new(title_id)
        .z_index(26)
        .static_text(tokens.selectable_text(title, title_style, TextAlign::Left));
    if is_open {
        title_spec =
            title_spec.semantics(SemanticsNode::new(title_id, Role::Heading, title).with_level(2));
    }
    tree.add_overlay_child(sheet.id(), title_spec, title_rect);

    let desc_lines = if description.is_empty() {
        0
    } else {
        estimate_wrapped_lines(description, content_w as f32, desc_size)
    };
    let raw_desc_h = desc_lines as f64 * desc_lh;
    let desc_y = title_rect.y + title_rect.height + gap * 0.5;
    let desc_h = raw_desc_h.min((btn_y - 2.0 * gap - desc_y).max(0.0));
    let desc_rect = Rect {
        x: panel_rect.x + padding,
        y: desc_y,
        width: content_w,
        height: desc_h,
    };
    let mut desc_spec = PartSpec::new(description_id)
        .z_index(26)
        .static_text(tokens.selectable_text(description, desc_style, TextAlign::Left));
    if is_open {
        desc_spec =
            desc_spec.semantics(SemanticsNode::new(description_id, Role::Label, description));
    }
    tree.add_overlay_child(sheet.id(), desc_spec, desc_rect);

    let max_label_w = estimate_text_width(close_label, tokens.font_size)
        .max(estimate_text_width(action_label, tokens.font_size));
    let ideal_btn_w = f64::from((max_label_w * 1.15 + 2.0 * tokens.pad_x + 16.0).ceil()).max(96.0);
    let btn_w = ideal_btn_w.min(((panel_rect.width - 2.0 * padding - gap) * 0.5).max(0.0));
    let action_rect = Rect {
        x: panel_rect.x + panel_rect.width - btn_w - padding,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };
    let close_rect = Rect {
        x: action_rect.x - btn_w - gap,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };

    let close_style = tokens.role_style(ThemeRole::Control);
    let action_style = sheet_primary_action_style(tokens);
    for (id, label, bounds, style) in [
        (close_id, close_label, close_rect, close_style),
        (action_id, action_label, action_rect, action_style),
    ] {
        let mut button = PartSpec::new(id)
            .z_index(26)
            .interactive(is_open)
            .cursor(CursorIcon::Pointer)
            .state(PartState::new().with_flag(PartStateFlags::PRESSED, sheet.is_pressed(id)))
            .text(label)
            .style(style);
        if is_open {
            button = button.semantics(SemanticsNode::new(id, Role::Button, label));
        }
        tree.add_overlay_child(sheet.id(), button, bounds);
    }
}
