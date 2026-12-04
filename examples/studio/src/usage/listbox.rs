use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    listbox::{listbox_height, measure_listbox_width, mount_listbox},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Enabled capabilities";
pub const OPTIONS: [(&str, bool); 5] = [
    ("GPU acceleration", false),
    ("Taffy Flexbox layout", false),
    ("Legacy OpenGL backend", true),
    ("AccessKit screen reader", false),
    ("WAI-ARIA 1.2 audit", false),
];

pub fn create_listbox(ids: [NodeId; 5], timer_id: TimerId) -> Listbox {
    let items = ids
        .into_iter()
        .zip(OPTIONS)
        .map(|(id, (label, disabled))| ListboxItem {
            id,
            label: label.to_owned(),
            disabled,
        });
    Listbox::new(items, SelectionMode::Multiple, timer_id).with_allow_empty(true)
}

pub fn status_text(listbox: &Listbox) -> Cow<'static, str> {
    let labels: Vec<&str> = listbox
        .items()
        .iter()
        .filter(|item| listbox.is_selected(item.id))
        .map(|item| item.label.as_str())
        .collect();
    if labels.is_empty() {
        Cow::Borrowed("Selected (0): None")
    } else {
        Cow::Owned(format!(
            "Selected ({}): {}",
            labels.len(),
            labels.join(", ")
        ))
    }
}

pub fn measure_width(
    listbox: &Listbox,
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let scale = scale.max(0.01);
    let pixel_scale = f64::from(scale);
    let label_metrics = engine.measure_text_aligned(
        LABEL,
        tokens.control_text(tokens.fg),
        TextAlign::Left,
        None,
        scale,
    );
    let label_w = ((f64::from(label_metrics.width) * pixel_scale).ceil() / pixel_scale).ceil();
    measure_listbox_width(listbox, tokens, engine, scale)
        .max(label_w)
        .max(240.0)
}

pub fn mount_listbox_preview(
    tree: &mut UnstyledTree,
    listbox: &Listbox,
    [listbox_id, label_id, status_id]: [NodeId; 3],
    area: Rect,
    width: f64,
    tokens: &GeistTokens,
) {
    let label_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_w = width.min(area.width).max(0.0);
    let box_h = listbox_height(listbox, tokens);
    let total_h = label_h + gap + box_h + gap + label_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let label_rect = Rect {
        x,
        y: start_y,
        width: box_w,
        height: label_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let listbox_rect = Rect {
        x,
        y: label_rect.y + label_h + gap,
        width: box_w,
        height: box_h,
    };
    mount_listbox(
        tree,
        listbox,
        listbox_id,
        LABEL,
        Some(label_id),
        listbox_rect,
        tokens,
    );

    let status = status_text(listbox);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(box_w);
    let status_w = box_w.max(420.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: listbox_rect.y + box_h + gap,
        width: status_w,
        height: label_h,
    };
    let status_style = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    tree.add_overlay(
        PartSpec::new(status_id)
            .z_index(1)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, status.clone())
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                cx.draw_text_centered_cow(rect, status.clone(), status_style);
            }),
        status_rect,
    );
}

pub fn handle_event(listbox: &mut Listbox, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
    listbox.handle_event(event, now)
}
