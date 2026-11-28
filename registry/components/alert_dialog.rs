//! Neutral AlertDialog recipe — confirmation modal (`h=32 · font=12 · r=8`).
//! Installed via `uicraft add alert-dialog`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

#[allow(clippy::too_many_arguments)]
pub fn mount_alert_dialog(
    tree: &mut UnstyledTree,
    dialog: &AlertDialog,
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

    tree.add_overlay(
        PartSpec::new(backdrop_id)
            .z_index(20)
            .interactive(true)
            .style(Style::new().base(BoxStyle::new().bg(Color::from_rgba8(0, 0, 0, 155)))),
        Rect {
            x: 0.0,
            y: 0.0,
            width: viewport.width,
            height: viewport.height,
        },
    );

    let panel_w = 400.0_f64.min((viewport.width - 48.0).max(260.0));
    let panel_h = 172.0;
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
                .style(tokens.overlay_style()),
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
            .text("Cancel")
            .semantics(SemanticsNode::new(cancel_id, Role::Button, "Cancel"))
            .style(btn_style.clone()),
        cancel_rect,
    );
    tree.add_overlay_child(
        dialog.id(),
        PartSpec::new(confirm_id)
            .interactive(true)
            .text("Continue")
            .semantics(SemanticsNode::new(confirm_id, Role::Button, "Continue"))
            .style(btn_style),
        confirm_rect,
    );
}
