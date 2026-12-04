//! Neutral Dialog recipe — centered modal overlay with backdrop + FocusTrap action buttons.
//! Control standard: `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add dialog`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::{GeistTokens, ThemeRole};

pub fn dialog_panel_style(tokens: &GeistTokens) -> Style {
    tokens.themed("dialog", ThemeRole::Overlay)
}

/// Mounts a modal dialog overlay with backdrop, Cancel, and Confirm buttons (neutral standard).
#[allow(clippy::too_many_arguments)]
pub fn mount_dialog_overlay(
    tree: &mut UnstyledTree,
    dialog: &Dialog,
    backdrop_id: NodeId,
    cancel_id: NodeId,
    confirm_id: NodeId,
    title: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_dialog(
        tree,
        dialog,
        [backdrop_id, cancel_id, confirm_id],
        None,
        title,
        viewport,
        tokens,
    );
}

/// Mount a dialog with a separate selectable heading and a matching accessible name.
pub fn mount_dialog_overlay_with_title(
    tree: &mut UnstyledTree,
    dialog: &Dialog,
    [backdrop, cancel, confirm, heading]: [NodeId; 4],
    title: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    mount_dialog(
        tree,
        dialog,
        [backdrop, cancel, confirm],
        Some(heading),
        title,
        viewport,
        tokens,
    );
}

fn mount_dialog(
    tree: &mut UnstyledTree,
    dialog: &Dialog,
    [backdrop_id, cancel_id, confirm_id]: [NodeId; 3],
    title_id: Option<NodeId>,
    title: &'static str,
    viewport: Size,
    tokens: &GeistTokens,
) {
    if !dialog.is_open() {
        return;
    }

    let backdrop_rect = Rect {
        x: 0.0,
        y: 0.0,
        width: viewport.width,
        height: viewport.height,
    };
    tree.add_overlay(
        PartSpec::new(backdrop_id)
            .z_index(20)
            .interactive(true)
            .cursor(CursorIcon::Default)
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, 145)))),
        backdrop_rect,
    );

    let padding = 2.0 * f64::from(tokens.pad_x);
    let vertical_padding = 2.0 * f64::from(tokens.pad_y);
    let gap = f64::from(tokens.gap);
    let btn_h = f64::from(tokens.ctrl_height);
    let panel_style = dialog_panel_style(tokens);
    let style = panel_style.resolve(&PartState::new());
    let font_size = style.font_size.unwrap_or(tokens.font_size + 2.0);
    let title_style = TextStyle {
        size: font_size,
        bold: style.font_bold.unwrap_or(true),
        rgb: style
            .text_color
            .unwrap_or_else(|| GeistTokens::rgb(tokens.fg)),
        family: style.font_family.unwrap_or_default(),
        weight: style.font_weight,
        italic: style.font_italic.unwrap_or(false),
        overflow: TextOverflow::Ellipsis,
        ..TextStyle::default()
    };
    let title_height = f64::from((tokens.line_height + 4.0).max(font_size * 1.4));
    let panel_w = (viewport.width - 2.0 * padding).clamp(0.0, 420.0);
    let panel_h = vertical_padding * 2.0 + title_height + 2.0 * gap + btn_h;
    let panel_rect = Rect {
        x: (viewport.width - panel_w) * 0.5,
        y: (viewport.height - panel_h) * 0.5,
        width: panel_w,
        height: panel_h,
    };

    let children = title_id.into_iter().chain([cancel_id, confirm_id]);
    if let Some(mut sem) = dialog.semantics_node(title, panel_rect, children) {
        let mut panel = PartSpec::new(dialog.id())
            .z_index(25)
            .text_selection_scope()
            .interactive(true)
            .cursor(CursorIcon::Default)
            .style(panel_style);
        if let Some(id) = title_id {
            sem = sem.with_labelled_by([id]);
        } else {
            panel = panel.render_slot(move |cx, rect, _| {
                cx.draw_text_left_cow(
                    dialog_title_rect(rect, padding, vertical_padding, title_height),
                    title,
                    title_style,
                );
            });
        }
        tree.add_overlay(panel.semantics(sem), panel_rect);
        if let Some(id) = title_id {
            tree.add_overlay_child(
                dialog.id(),
                PartSpec::new(id)
                    .semantics(SemanticsNode::new(id, Role::Heading, title).with_level(2))
                    .static_text(tokens.selectable_text(title, title_style, TextAlign::Left)),
                dialog_title_rect(panel_rect, padding, vertical_padding, title_height),
            );
        }
    }

    let btn_w = ((panel_w - 2.0 * padding - gap) * 0.5).clamp(0.0, 96.0);
    let btn_y = panel_rect.y + panel_rect.height - btn_h - vertical_padding;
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

    let btn_style = tokens.role_style(ThemeRole::Control);
    for (id, label, bounds) in [
        (cancel_id, "Cancel", cancel_rect),
        (confirm_id, "Confirm", confirm_rect),
    ] {
        let button = PartSpec::new(id)
            .interactive(true)
            .cursor(CursorIcon::Pointer)
            .state(PartState::new().with_flag(PartStateFlags::PRESSED, dialog.is_pressed(id)))
            .text(label)
            .semantics(SemanticsNode::new(id, Role::Button, label))
            .style(btn_style.clone());
        tree.add_overlay_child(dialog.id(), button, bounds);
    }
}

fn dialog_title_rect(panel: Rect, padding: f64, vertical_padding: f64, height: f64) -> Rect {
    Rect {
        x: panel.x + padding,
        y: panel.y + vertical_padding,
        width: (panel.width - 2.0 * padding).max(0.0),
        height,
    }
}
