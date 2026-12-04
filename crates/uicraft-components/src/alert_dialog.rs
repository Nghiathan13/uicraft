//! Neutral AlertDialog recipe — confirmation modal (`h=32 buttons · font=12 · r=12 panel · r=8 buttons`).
//! Installed via `uicraft add alert-dialog`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

/// Panel surface style (`[parts.alert_dialog]` -> `[parts.dialog]`).
pub fn alert_dialog_panel_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("alert_dialog", ThemeRole::Overlay);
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

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let f = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * f).round() as u8 };
    Color::from_rgba8(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

/// Destructive confirm action style (`[parts.alert_dialog_confirm]` -> WCAG-AA verified `danger`).
pub fn alert_dialog_confirm_style(tokens: &GeistTokens) -> Style {
    let bg = tokens.danger;
    let (fg, shift_target) =
        if contrast_ratio(tokens.primary_fg, bg) >= contrast_ratio(tokens.fg, bg) {
            (tokens.primary_fg, tokens.primary_bg)
        } else {
            (tokens.fg, tokens.canvas)
        };
    let hover_bg = lerp_color(bg, shift_target, 0.14);
    let pressed_bg = lerp_color(bg, shift_target, 0.24);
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
    tokens.themed_only("alert_dialog_confirm", default)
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

/// Mounts an explicit-choice modal `AlertDialog` overlay with backdrop, heading, description,
/// safe Cancel button (`ThemeRole::Control`), and destructive Confirm button.
#[allow(clippy::too_many_arguments)]
pub fn mount_alert_dialog(
    tree: &mut UnstyledTree,
    dialog: &AlertDialog,
    backdrop_id: NodeId,
    title_id: NodeId,
    description_id: NodeId,
    title: &'static str,
    description: &'static str,
    cancel_label: &'static str,
    confirm_label: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !dialog.is_open() {
        return;
    }

    let cancel_id = dialog.cancel_id();
    let confirm_id = dialog.confirm_id();

    tree.add_overlay(
        PartSpec::new(backdrop_id)
            .z_index(20)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, 155)))),
        Rect {
            x: 0.0,
            y: 0.0,
            width: viewport.width,
            height: viewport.height,
        },
    );

    let padding = 2.0 * f64::from(tokens.pad_x);
    let vertical_padding = 2.0 * f64::from(tokens.pad_y);
    let gap = f64::from(tokens.gap);
    let btn_h = f64::from(tokens.ctrl_height);

    let panel_style = alert_dialog_panel_style(tokens);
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

    let panel_w = (viewport.width - 2.0 * padding).clamp(0.0, 420.0);
    let content_w = (panel_w - 2.0 * padding).max(0.0);

    let title_lines = estimate_wrapped_lines(title, content_w as f32, title_size);
    let raw_title_h = title_lines as f64 * title_lh;
    let desc_lines = if description.is_empty() {
        0
    } else {
        estimate_wrapped_lines(description, content_w as f32, desc_size)
    };
    let raw_desc_h = desc_lines as f64 * desc_lh;
    let desc_section_h = if description.is_empty() {
        0.0
    } else {
        gap * 0.5 + raw_desc_h
    };
    let raw_panel_h = vertical_padding * 2.0 + raw_title_h + desc_section_h + 2.0 * gap + btn_h;
    let max_panel_h = (viewport.height - 2.0 * vertical_padding).max(0.0);
    let panel_h = raw_panel_h.min(max_panel_h);
    let panel_rect = Rect {
        x: ((viewport.width - panel_w) * 0.5).max(0.0),
        y: ((viewport.height - panel_h) * 0.5).max(0.0),
        width: panel_w,
        height: panel_h,
    };

    let Some(sem) = dialog.semantics_node_labelled(
        title_id,
        description_id,
        panel_rect,
        [title_id, description_id, cancel_id, confirm_id],
    ) else {
        return;
    };

    tree.add_overlay(
        PartSpec::new(dialog.id())
            .text_selection_scope()
            .z_index(25)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .semantics(sem)
            .style(panel_style),
        panel_rect,
    );

    let btn_y = (panel_rect.y + panel_rect.height - btn_h - vertical_padding).max(panel_rect.y);
    let title_y = panel_rect.y + vertical_padding;
    let title_h = raw_title_h.min((btn_y - gap - title_y).max(0.0));
    let title_rect = Rect {
        x: panel_rect.x + padding,
        y: title_y,
        width: content_w,
        height: title_h,
    };
    tree.add_overlay_child(
        dialog.id(),
        PartSpec::new(title_id)
            .z_index(26)
            .semantics(SemanticsNode::new(title_id, Role::Heading, title).with_level(2))
            .static_text(tokens.selectable_text(title, title_style, TextAlign::Left)),
        title_rect,
    );

    let desc_y = title_rect.y + title_rect.height + gap * 0.5;
    let desc_h = raw_desc_h.min((btn_y - 2.0 * gap - desc_y).max(0.0));
    let desc_rect = Rect {
        x: panel_rect.x + padding,
        y: desc_y,
        width: content_w,
        height: desc_h,
    };
    tree.add_overlay_child(
        dialog.id(),
        PartSpec::new(description_id)
            .z_index(26)
            .semantics(SemanticsNode::new(description_id, Role::Label, description))
            .static_text(tokens.selectable_text(description, desc_style, TextAlign::Left)),
        desc_rect,
    );

    let max_label_w = estimate_text_width(cancel_label, tokens.font_size)
        .max(estimate_text_width(confirm_label, tokens.font_size));
    let ideal_btn_w = f64::from((max_label_w * 1.15 + 2.0 * tokens.pad_x + 16.0).ceil()).max(96.0);
    let btn_w = ideal_btn_w.min(((panel_w - 2.0 * padding - gap) * 0.5).max(0.0));
    let confirm_rect = Rect {
        x: panel_rect.x + panel_rect.width - btn_w - padding,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };
    let cancel_rect = Rect {
        x: confirm_rect.x - btn_w - gap,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };

    let cancel_style = tokens.role_style(ThemeRole::Control);
    let confirm_style = alert_dialog_confirm_style(tokens);
    for (id, label, bounds, style) in [
        (cancel_id, cancel_label, cancel_rect, cancel_style),
        (confirm_id, confirm_label, confirm_rect, confirm_style),
    ] {
        let button = PartSpec::new(id)
            .z_index(26)
            .interactive(true)
            .cursor(CursorIcon::Pointer)
            .state(PartState::new().with_flag(PartStateFlags::PRESSED, dialog.is_pressed(id)))
            .text(label)
            .semantics(SemanticsNode::new(id, Role::Button, label))
            .style(style);
        tree.add_overlay_child(dialog.id(), button, bounds);
    }
}
