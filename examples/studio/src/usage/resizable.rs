use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    resizable::{ResizableMetrics, ResizableRenderConfig, mount_resizable, resizable_pane_style},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Split workspace";
pub const PRIMARY_LABEL: &str = "Inspector";
pub const SECONDARY_LABEL: &str = "Canvas";
pub const HANDLE_LABEL: &str = "Resize inspector";
pub const COLLAPSE_LABEL: &str = "Collapse pane";
pub const RESTORE_LABEL: &str = "Restore pane";

pub fn create_resizable(
    handle_id: NodeId,
    primary_pane_id: NodeId,
    toggle_btn_id: NodeId,
) -> (Resizable, Button) {
    let resizable = Resizable::new(
        handle_id,
        Orientation::Horizontal,
        120.0,
        360.0,
        220.0,
        15.0,
    )
    .with_controls(primary_pane_id);
    (resizable, Button::new(toggle_btn_id))
}

pub fn owns_node(resizable: &Resizable, extra_ids: &[NodeId], id: NodeId) -> bool {
    id == resizable.handle_id() || resizable.controls() == Some(id) || extra_ids.contains(&id)
}

pub fn tab_order(resizable: &Resizable, toggle_btn_id: NodeId) -> Vec<NodeId> {
    let mut order = Vec::with_capacity(2);
    order.push(toggle_btn_id);
    if !resizable.is_disabled() {
        order.push(resizable.handle_id());
    }
    order
}

pub fn toggle_button_label(resizable: &Resizable) -> &'static str {
    if resizable.is_collapsed() {
        RESTORE_LABEL
    } else {
        COLLAPSE_LABEL
    }
}

pub fn measure_toggle_button_width(
    tokens: &GeistTokens,
    engine: &mut TextEngine,
    scale: f32,
) -> f64 {
    let resolved = button_style(tokens).resolve(&PartState::new());
    let style = TextStyle {
        size: resolved.font_size.unwrap_or(tokens.font_size),
        bold: resolved.font_bold.unwrap_or(false),
        family: resolved.font_family.unwrap_or_default(),
        weight: resolved.font_weight,
        italic: resolved.font_italic.unwrap_or(false),
        ..TextStyle::default()
    };
    let align = resolved.text_align.unwrap_or(TextAlign::Center);
    let pixel_scale = f64::from(scale.max(0.01));
    let max_text_w = [COLLAPSE_LABEL, RESTORE_LABEL]
        .into_iter()
        .map(|label| {
            let width = engine
                .measure_text_aligned(label, style, align, None, scale)
                .width;
            (f64::from(width) * pixel_scale).ceil() / pixel_scale
        })
        .fold(0.0, f64::max);
    (max_text_w + 2.0 * f64::from(tokens.pad_x)).ceil()
}

pub fn status_text(resizable: &Resizable, focused_node: Option<NodeId>) -> String {
    let width_text = if resizable.is_collapsed() {
        "Collapsed".to_owned()
    } else {
        format!("{:.0} px", resizable.primary_size())
    };
    let state = if resizable.is_dragging() {
        "Dragging"
    } else if focused_node == Some(resizable.handle_id()) || resizable.is_focused() {
        "Focused"
    } else {
        "Idle"
    };
    format!(
        "{PRIMARY_LABEL}: {width_text} ({:.0}..{:.0} px) · State: {state}",
        resizable.min_size(),
        resizable.max_size(),
    )
}

pub fn split_bounds(area: Rect, tokens: &GeistTokens) -> Rect {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_w = 540.0_f64.min(area.width).max(280.0_f64.min(area.width));
    let avail_h = (area.height - ctrl_h - line_h - 2.0 * gap).max(96.0);
    let split_h = 224.0_f64.min(avail_h);
    let total_h = ctrl_h + gap + split_h + gap + line_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    Rect {
        x,
        y: top_y + ctrl_h + gap,
        width: box_w,
        height: split_h,
    }
}

fn verified_fg(preferred: Color, bg: Color, fallback: Color) -> Color {
    if meets_wcag(preferred, bg, WcagLevel::AaNormal) {
        preferred
    } else {
        fallback
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_resizable_preview(
    tree: &mut UnstyledTree,
    resizable: &mut Resizable,
    toggle_btn: &Button,
    [group_id, primary_id, secondary_id, label_id, status_id]: [NodeId; 5],
    focused_node: Option<NodeId>,
    toggle_btn_width: f64,
    area: Rect,
    scale_factor: f64,
    tokens: &GeistTokens,
) -> ResizableMetrics {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_rect = split_bounds(area, tokens);
    let config = ResizableRenderConfig::new(group_id, primary_id, secondary_id)
        .with_container_label(LABEL)
        .with_labelled_by(Some(label_id))
        .with_primary_label(PRIMARY_LABEL)
        .with_secondary_label(SECONDARY_LABEL)
        .with_handle_label(HANDLE_LABEL)
        .with_scale_factor(scale_factor);
    resizable.set_available_size(config.available_size(
        tree,
        box_rect,
        resizable.orientation(),
        tokens,
    ));
    let header_y = box_rect.y - gap - ctrl_h;
    let btn_w = toggle_btn_width.min((box_rect.width * 0.55).max(96.0));

    let label_rect = Rect {
        x: box_rect.x,
        y: header_y + (ctrl_h - line_h) * 0.5,
        width: (box_rect.width - btn_w - gap).max(0.0),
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

    let btn_rect = Rect {
        x: box_rect.x + box_rect.width - btn_w,
        y: header_y,
        width: btn_w,
        height: ctrl_h,
    };
    tree.add_overlay(
        button_part(
            toggle_btn,
            toggle_button_label(resizable),
            tokens.control_layout(btn_w as f32),
            tokens,
        )
        .z_index(1),
        btn_rect,
    );

    let pane_resolved = resizable_pane_style(tokens).resolve(&PartState::new());
    let pane_bg = match pane_resolved.background {
        Some(Background::Solid(c)) => c,
        _ => tokens.surface,
    };
    let title_fg = verified_fg(tokens.fg, pane_bg, tokens.fg);
    let muted_fg = verified_fg(tokens.fg_muted, pane_bg, title_fg);
    let lh = f64::from(tokens.line_height);
    let lh_ratio = tokens.line_height / tokens.font_size.max(1.0);
    let pad = 10.0;
    let title_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(title_fg))
        .weight(600)
        .line_height(lh_ratio)
        .overflow(TextOverflow::Ellipsis);
    let body_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(muted_fg))
        .line_height(lh_ratio)
        .overflow(TextOverflow::Ellipsis);

    let size_line = format!("Width: {:.0} px", resizable.primary_size());
    let bounds_line = format!(
        "Bounds: {:.0}..{:.0}",
        resizable.min_size(),
        resizable.max_size()
    );
    let step_line = format!("Step: {:.0} px", resizable.step());

    let metrics = mount_resizable(
        tree,
        resizable,
        box_rect,
        &config,
        tokens,
        move |cx, rect| {
            let inner_w = (rect.width - pad * 2.0).max(0.0);
            if inner_w <= 0.0 {
                return;
            }
            let x = rect.x + pad;
            let mut y = rect.y + pad;
            cx.draw_text_left_cow(
                Rect {
                    x,
                    y,
                    width: inner_w,
                    height: lh,
                },
                PRIMARY_LABEL,
                title_style,
            );
            y += lh + 8.0;
            for line in [&size_line, &bounds_line, &step_line] {
                if y + lh <= rect.y + rect.height {
                    cx.draw_text_left_cow(
                        Rect {
                            x,
                            y,
                            width: inner_w,
                            height: lh,
                        },
                        Cow::Owned(line.clone()),
                        body_style,
                    );
                }
                y += lh + 4.0;
            }
        },
        move |cx, rect| {
            let inner_w = (rect.width - pad * 2.0).max(0.0);
            if inner_w <= 0.0 {
                return;
            }
            let x = rect.x + pad;
            let mut y = rect.y + pad;
            cx.draw_text_left_cow(
                Rect {
                    x,
                    y,
                    width: inner_w,
                    height: lh,
                },
                SECONDARY_LABEL,
                title_style,
            );
            y += lh + 8.0;
            for hint in [
                "←/→  Resize (±15 px)",
                "Shift+←/→  Large (±60 px)",
                "Home/End · Enter · Esc",
            ] {
                if y + lh <= rect.y + rect.height {
                    cx.draw_text_left_cow(
                        Rect {
                            x,
                            y,
                            width: inner_w,
                            height: lh,
                        },
                        hint,
                        body_style,
                    );
                }
                y += lh + 4.0;
            }
        },
    );

    let status = status_text(resizable, focused_node);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(box_rect.width);
    let status_w = box_rect.width.max(460.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: box_rect.y + box_rect.height + gap,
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
            .render_slot(move |cx, r, _| {
                cx.draw_text_centered_cow(r, Cow::Owned(status.clone()), status_style);
            }),
        status_rect,
    );

    metrics
}
