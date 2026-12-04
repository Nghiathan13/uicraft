use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    button::{button_part, button_style},
    tokens::GeistTokens,
    virtual_list::{
        VirtualListMetrics, VirtualListRenderConfig, VirtualListRowContent, mount_virtual_list,
        virtual_list_metrics,
    },
};

pub const LABEL: &str = "Runtime event stream";
pub const TOGGLE_HEIGHT_LABEL: &str = "Toggle row height";
pub const ROW_COUNT: usize = 10_000;
pub const ROW_ID_BASE: u64 = 100_000;

const SUBSYSTEMS: [&str; 8] = [
    "scheduler",
    "gpu-pass",
    "taffy-layout",
    "accesskit",
    "text-shaper",
    "damage-rect",
    "hot-reload",
    "ipc-bridge",
];
const LEVELS: [&str; 4] = ["INFO", "SYNC", "TRACE", "WARN"];
const SHARDS: [&str; 4] = ["core-0", "render-1", "ui-2", "io-3"];

pub const fn default_row_height(index: usize) -> f64 {
    match index % 5 {
        0 => 76.0,
        1 | 3 => 54.0,
        _ => 36.0,
    }
}

pub const fn row_node_id(index: usize) -> NodeId {
    NodeId(ROW_ID_BASE + index as u64)
}

pub fn row_from_id(id: NodeId) -> Option<usize> {
    let idx = id.0.checked_sub(ROW_ID_BASE)? as usize;
    (idx < ROW_COUNT).then_some(idx)
}

pub fn owns_node(list: &VirtualList, id: NodeId) -> bool {
    id == list.id() || row_from_id(id).is_some()
}

pub fn create_virtual_list(list_id: NodeId, toggle_btn_id: NodeId) -> (VirtualList, Button) {
    let heights: Vec<f64> = (0..ROW_COUNT).map(default_row_height).collect();
    let list = VirtualList::new(
        list_id,
        heights,
        Size {
            width: 492.0,
            height: 262.0,
        },
    );
    let toggle_btn = Button::new(toggle_btn_id);
    (list, toggle_btn)
}

pub fn row_content(index: usize, height: f64) -> VirtualListRowContent {
    let subsystem = SUBSYSTEMS[index % SUBSYSTEMS.len()];
    let level = LEVELS[(index * 3 + 1) % LEVELS.len()];
    let shard = SHARDS[(index / SUBSYSTEMS.len()) % SHARDS.len()];
    let frame = 10_000 + index;
    let latency = 18 + ((index * 37 + 11) % 240);

    let item = VirtualListRowContent::new(format!("#{:05} · {subsystem}", index + 1))
        .with_badge(format!("{level} · {}px", height as u32));
    if height >= 66.0 {
        item.with_subtitle(format!(
            "Shard {shard} · frame {frame} · {latency}µs — Fenwick O(log N) layout diagnostic trace and region damage checkpoint"
        ))
    } else if height >= 46.0 {
        item.with_subtitle(format!(
            "Shard {shard} · frame {frame} · {latency}µs dispatch"
        ))
    } else {
        item
    }
}

pub fn toggle_focused_row_height(list: &mut VirtualList) -> Vec<Effect> {
    let Some(idx) = list.focused_index() else {
        return Vec::new();
    };
    let current = list.virtualizer().height_of(idx);
    let next = if current >= 70.0 { 36.0 } else { 76.0 };
    let delta = list.set_item_height(idx, next);
    let mut effects = list.scroll_index_into_view(idx);
    if delta != 0.0 && !effects.contains(&Effect::RequestRedraw) {
        effects.push(Effect::RequestRedraw);
    }
    effects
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
    let width = engine
        .measure_text_aligned(TOGGLE_HEIGHT_LABEL, style, align, None, scale)
        .width;
    let width = (f64::from(width) * pixel_scale).ceil() / pixel_scale;
    (width + 2.0 * f64::from(tokens.pad_x)).ceil()
}

pub fn status_text(list: &VirtualList, mounted_count: usize) -> String {
    let focused = list
        .focused_index()
        .map_or_else(|| "None".to_owned(), |i| format!("#{}", i + 1));
    let selected = list
        .selected_index()
        .map_or_else(|| "None".to_owned(), |i| format!("#{}", i + 1));
    format!(
        "Focus: {focused}/{} · Selected: {selected} · Mounted: {mounted_count}/{} · Scroll: {:.0}/{:.0}px",
        list.len(),
        list.len(),
        list.scroll_y(),
        list.total_height(),
    )
}

pub fn tab_order(
    list_id: NodeId,
    toggle_btn_id: NodeId,
    scrollbar_id: Option<NodeId>,
) -> Vec<NodeId> {
    let mut order = Vec::with_capacity(3);
    order.push(toggle_btn_id);
    order.push(list_id);
    if let Some(sb) = scrollbar_id {
        order.push(sb);
    }
    order
}

pub fn list_bounds(area: Rect, tokens: &GeistTokens) -> Rect {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let box_w = 508.0_f64.min(area.width).max(260.0_f64.min(area.width));
    let avail_h = (area.height - ctrl_h - line_h - 2.0 * gap).max(96.0);
    let list_h = 264.0_f64.min(avail_h);
    let total_h = ctrl_h + gap + list_h + gap + line_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let top_y = area.y + ((area.height - total_h) * 0.5).max(0.0);
    Rect {
        x,
        y: top_y + ctrl_h + gap,
        width: box_w,
        height: list_h,
    }
}

pub fn preview_metrics(area: Rect, tokens: &GeistTokens) -> VirtualListMetrics {
    virtual_list_metrics(list_bounds(area, tokens))
}

#[allow(clippy::too_many_arguments)]
pub fn mount_virtual_list_preview(
    tree: &mut UnstyledTree,
    list: &VirtualList,
    toggle_btn: &Button,
    [label_id, status_id]: [NodeId; 2],
    scrollbar_id: NodeId,
    scrollbar_dragging: bool,
    focused_node: Option<NodeId>,
    toggle_btn_width: f64,
    area: Rect,
    tokens: &GeistTokens,
) -> VirtualListMetrics {
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let list_rect = list_bounds(area, tokens);
    let header_y = list_rect.y - gap - ctrl_h;
    let btn_w = toggle_btn_width.min((list_rect.width * 0.55).max(96.0));

    let label_rect = Rect {
        x: list_rect.x,
        y: header_y + (ctrl_h - line_h) * 0.5,
        width: (list_rect.width - btn_w - gap).max(0.0),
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
        x: list_rect.x + list_rect.width - btn_w,
        y: header_y,
        width: btn_w,
        height: ctrl_h,
    };
    tree.add_overlay(
        button_part(
            toggle_btn,
            TOGGLE_HEIGHT_LABEL,
            tokens.control_layout(btn_w as f32),
            tokens,
        )
        .z_index(1),
        btn_rect,
    );

    let config = VirtualListRenderConfig::new(LABEL)
        .with_labelled_by(Some(label_id))
        .with_scrollbar(Some(scrollbar_id), scrollbar_dragging)
        .with_focused_node(focused_node);
    let metrics = mount_virtual_list(
        tree,
        list,
        list_rect,
        &config,
        row_node_id,
        |idx| row_content(idx, list.virtualizer().height_of(idx)),
        tokens,
    );

    let scroll_y = list.scroll_y();
    let vp_h = metrics.viewport_rect.height;
    let mounted_count = list
        .virtualizer()
        .visible_items(scroll_y, vp_h, list.overscan())
        .into_iter()
        .filter(|item| {
            let top = item.offset - scroll_y;
            let bottom = top + item.height;
            bottom > 0.0 && top < vp_h
        })
        .count();

    let status = status_text(list, mounted_count);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(list_rect.width);
    let status_w = list_rect.width.max(460.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: list_rect.y + list_rect.height + gap,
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

pub fn handle_event(list: &mut VirtualList, event: &InputEvent) -> Vec<Effect> {
    list.handle_event_with_items(event, row_from_id)
}
