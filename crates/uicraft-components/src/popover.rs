//! Neutral Popover recipe — anchored non-modal floating dialog (`r=12 · font=12 · r=8 buttons`).
//! Installed via `uicraft add popover`. Override `.style(...)` freely whenever needed.

use std::borrow::Cow;

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

/// Panel surface style (`[parts.popover]` -> `[parts.dialog]`).
pub fn popover_surface_style(tokens: &GeistTokens) -> Style {
    let base = tokens.themed("popover", ThemeRole::Overlay);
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

/// Primary action button style (`[parts.popover_action]` -> WCAG-AA verified primary tokens).
pub fn popover_primary_action_style(tokens: &GeistTokens) -> Style {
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
    tokens.themed_only("popover_action", default)
}

/// Trigger button part wired with `Popover` `OPEN`/`PRESSED`/`DISABLED` state and WAI-ARIA `expanded`/`controls`.
pub fn popover_trigger_part(
    popover: &Popover,
    label: impl Into<Cow<'static, str>>,
    layout: taffy::Style,
    tokens: &GeistTokens,
) -> PartSpec {
    let label = label.into();
    let disabled = popover.is_disabled();
    PartSpec::new(popover.trigger_id())
        .layout(layout)
        .interactive(true)
        .cursor(if disabled {
            CursorIcon::NotAllowed
        } else {
            CursorIcon::Pointer
        })
        .state(
            PartState::new()
                .with_flag(PartStateFlags::OPEN, popover.is_open())
                .with_flag(PartStateFlags::PRESSED, popover.is_trigger_pressed())
                .with_flag(PartStateFlags::DISABLED, disabled),
        )
        .text(label.clone())
        .semantics(popover.trigger_semantics_node(label, Rect::default()))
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

/// Mounts an anchored floating non-modal `Popover` dialog (`z_index(24)`) positioned via
/// [`Popover::compute_popup_rect`] with heading, wrapped description, primary action button,
/// and `Done` close button.
#[allow(clippy::too_many_arguments)]
pub fn mount_popover(
    tree: &mut UnstyledTree,
    popover: &Popover,
    title_id: NodeId,
    description_id: NodeId,
    action: &Button,
    close: &Button,
    title: &'static str,
    description: &'static str,
    action_label: &'static str,
    close_label: &'static str,
    anchor: Rect,
    preferred_width: f64,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !popover.is_open() {
        return;
    }

    let padding = 2.0 * f64::from(tokens.pad_x);
    let vertical_padding = 2.0 * f64::from(tokens.pad_y);
    let gap = f64::from(tokens.gap);
    let btn_h = f64::from(tokens.ctrl_height);
    let vp_pad = 12.0;

    let panel_style = popover_surface_style(tokens);
    let resolved_panel = panel_style.resolve(&PartState::new());
    let custom_popover = tokens.part("popover").is_some();
    let title_size = if custom_popover {
        resolved_panel.font_size.unwrap_or(tokens.font_size + 2.0)
    } else {
        tokens.font_size + 2.0
    };
    let title_bold = if custom_popover {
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

    let panel_w = (viewport.width - 2.0 * vp_pad).clamp(0.0, preferred_width.max(0.0));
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
    let max_panel_h = (viewport.height - 2.0 * vp_pad).max(0.0);
    let panel_h = raw_panel_h.min(max_panel_h);
    let content_size = Size {
        width: panel_w,
        height: panel_h,
    };
    let pos = popover.compute_popup_rect(anchor, content_size, viewport);
    let panel_rect = pos.rect;

    let action_id = action.id();
    let close_id = close.id();
    let Some(sem) = popover.content_semantics_node_labelled(
        title_id,
        description_id,
        panel_rect,
        [title_id, description_id, action_id, close_id],
    ) else {
        return;
    };

    tree.add_overlay(
        PartSpec::new(popover.content_id())
            .text_selection_scope()
            .z_index(24)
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
        popover.content_id(),
        PartSpec::new(title_id)
            .z_index(25)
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
        popover.content_id(),
        PartSpec::new(description_id)
            .z_index(25)
            .semantics(SemanticsNode::new(description_id, Role::Label, description))
            .static_text(tokens.selectable_text(description, desc_style, TextAlign::Left)),
        desc_rect,
    );

    let max_label_w = estimate_text_width(action_label, tokens.font_size)
        .max(estimate_text_width(close_label, tokens.font_size));
    let ideal_btn_w = f64::from((max_label_w * 1.15 + 2.0 * tokens.pad_x + 16.0).ceil()).max(96.0);
    let btn_w = ideal_btn_w.min(((panel_w - 2.0 * padding - gap) * 0.5).max(0.0));
    let close_rect = Rect {
        x: panel_rect.x + panel_rect.width - btn_w - padding,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };
    let action_rect = Rect {
        x: close_rect.x - btn_w - gap,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };

    let action_style = popover_primary_action_style(tokens);
    let close_style = tokens.role_style(ThemeRole::Control);
    for (btn, label, bounds, style) in [
        (action, action_label, action_rect, action_style),
        (close, close_label, close_rect, close_style),
    ] {
        let disabled = btn.is_disabled();
        let part = PartSpec::new(btn.id())
            .z_index(25)
            .interactive(true)
            .cursor(if disabled {
                CursorIcon::NotAllowed
            } else {
                CursorIcon::Pointer
            })
            .state(
                PartState::new()
                    .with_flag(PartStateFlags::PRESSED, btn.is_pressed())
                    .with_flag(PartStateFlags::DISABLED, disabled),
            )
            .text(label)
            .semantics(btn.semantics_node(label, Rect::default()))
            .style(style);
        tree.add_overlay_child(popover.content_id(), part, bounds);
    }
}
