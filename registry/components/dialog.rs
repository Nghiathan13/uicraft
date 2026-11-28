//! Neutral Dialog recipe — centered modal overlay with backdrop + FocusTrap action buttons.
//! Control standard: `h=32 · font=12 · lh=16 · pad=8x12 · r=8`.
//! Installed via `uicraft add dialog`. Edit freely to fit your design system.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn dialog_panel_style(tokens: &GeistTokens) -> Style {
    tokens.overlay_style()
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
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, 145)))),
        backdrop_rect,
    );

    let panel_w = 420.0_f64.min((viewport.width - 48.0).max(260.0));
    let panel_h = 180.0;
    let panel_rect = Rect {
        x: (viewport.width - panel_w) * 0.5,
        y: (viewport.height - panel_h) * 0.5,
        width: panel_w,
        height: panel_h,
    };

    if let Some(sem) = dialog.semantics_node(title, panel_rect, [cancel_id, confirm_id]) {
        tree.add_overlay(
            PartSpec::new(dialog.id())
                .z_index(25)
                .interactive(true)
                .text(title)
                .semantics(sem)
                .style(dialog_panel_style(tokens)),
            panel_rect,
        );
    }

    let btn_w = 96.0;
    let btn_h = tokens.ctrl_height as f64;
    let btn_y = panel_rect.y + panel_rect.height - btn_h - 16.0;
    let confirm_rect = Rect {
        x: panel_rect.x + panel_rect.width - btn_w - 16.0,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };
    let cancel_rect = Rect {
        x: confirm_rect.x - btn_w - tokens.gap as f64,
        y: btn_y,
        width: btn_w,
        height: btn_h,
    };

    let btn_style = tokens.interactive_style();

    tree.add_overlay_child(
        dialog.id(),
        PartSpec::new(cancel_id)
            .interactive(true)
            .state(PartState::new().with_flag(PartStateFlags::PRESSED, dialog.is_pressed(cancel_id)))
            .text("Cancel")
            .semantics(SemanticsNode::new(cancel_id, Role::Button, "Cancel"))
            .style(btn_style.clone()),
        cancel_rect,
    );

    tree.add_overlay_child(
        dialog.id(),
        PartSpec::new(confirm_id)
            .interactive(true)
            .state(
                PartState::new().with_flag(PartStateFlags::PRESSED, dialog.is_pressed(confirm_id)),
            )
            .text("Confirm")
            .semantics(SemanticsNode::new(confirm_id, Role::Button, "Confirm"))
            .style(btn_style),
        confirm_rect,
    );
}
