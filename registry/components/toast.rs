//! Neutral Toast recipe — stacked notification cards (`r=12 · font=12 · gap=8`).
//! Installed via `uicraft add toast`. Override `.style(...)` freely whenever needed.

use uicraft::prelude::*;

use super::tokens::GeistTokens;

pub fn mount_toast_stack(
    tree: &mut UnstyledTree,
    queue: &ToastQueue,
    viewport: Size,
    tokens: &GeistTokens,
) {
    let card_w = 300.0_f64.min((viewport.width - 32.0).max(180.0));
    let card_h = 44.0;
    let gap = tokens.gap as f64;

    for (idx, item) in queue.items().iter().enumerate() {
        let y = viewport.height - 16.0 - (idx as f64 + 1.0) * card_h - (idx as f64) * gap;
        let rect = Rect {
            x: viewport.width - card_w - 16.0,
            y: y.max(16.0),
            width: card_w,
            height: card_h,
        };
        tree.add_overlay(
            PartSpec::new(item.id)
                .z_index(40)
                .interactive(true)
                .text(item.title.clone())
                .semantics(
                    SemanticsNode::new(item.id, Role::Status, item.title.clone())
                        .with_live(LiveRegion::Polite),
                )
                .style(tokens.overlay_style()),
            rect,
        );
    }
}
