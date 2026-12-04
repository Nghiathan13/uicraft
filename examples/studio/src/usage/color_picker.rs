use std::borrow::Cow;

use uicraft::behaviors::HsvColor;
use uicraft::prelude::*;
use uicraft_components::{
    color_picker::{color_picker_size, mount_color_picker},
    slider::slider_track_rect,
    tokens::GeistTokens,
};

pub const LABEL: &str = "Accent color";
pub const INITIAL_COLOR: HsvColor = HsvColor {
    h: 217.0,
    s: 0.78,
    v: 0.96,
    a: 1.0,
};

pub fn create_color_picker(area_id: NodeId, hue_id: NodeId, alpha_id: NodeId) -> ColorPicker {
    ColorPicker::new(area_id, hue_id, alpha_id, INITIAL_COLOR)
}

pub fn status_text(picker: &ColorPicker) -> String {
    format!(
        "{} · Hue {} · Alpha {}",
        picker.hex(),
        picker.hue_value_text(),
        picker.alpha_value_text(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn mount_color_picker_preview(
    tree: &mut UnstyledTree,
    picker: &ColorPicker,
    group_id: NodeId,
    swatch_id: NodeId,
    [label_id, status_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let picker_size = color_picker_size(tokens);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let total_h = line_h + gap + picker_size.height + gap + line_h;
    let origin_x = area.x + ((area.width - picker_size.width) * 0.5).max(0.0);
    let start_y = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let label_rect = Rect {
        x: origin_x,
        y: start_y,
        width: picker_size.width,
        height: line_h,
    };
    let label_style = tokens.control_text(tokens.fg);
    tree.add_overlay(
        PartSpec::new(label_id)
            .z_index(1)
            .semantics(SemanticsNode::new(label_id, Role::Label, LABEL))
            .static_text(tokens.selectable_text(LABEL, label_style, TextAlign::Left)),
        label_rect,
    );

    let panel_rect = mount_color_picker(
        tree,
        picker,
        group_id,
        LABEL,
        Some(label_id),
        swatch_id,
        Point {
            x: origin_x,
            y: label_rect.y + line_h + gap,
        },
        tokens,
    );

    let status = status_text(picker);
    let max_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(panel_rect.width);
    let status_w = panel_rect.width.max(300.0).min(max_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: panel_rect.y + panel_rect.height + gap,
        width: status_w,
        height: line_h,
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
                cx.draw_text_centered_cow(rect, Cow::Owned(status.clone()), status_style);
            }),
        status_rect,
    );
}

pub fn handle_event(
    picker: &mut ColorPicker,
    event: &InputEvent,
    area_rect: Rect,
    hue_bounds: Rect,
    alpha_bounds: Rect,
    tokens: &GeistTokens,
) -> Vec<Effect> {
    picker.handle_event_with_slider_bounds(
        event,
        area_rect,
        slider_track_rect(hue_bounds, Orientation::Horizontal, tokens),
        slider_track_rect(alpha_bounds, Orientation::Horizontal, tokens),
        hue_bounds,
        alpha_bounds,
    )
}
