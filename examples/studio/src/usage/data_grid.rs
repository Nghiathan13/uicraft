use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    data_grid::{
        DataGridCellOverflow, DataGridMetrics, DataGridRenderConfig, data_grid_metrics,
        mount_data_grid,
    },
    tokens::GeistTokens,
};

pub const LABEL: &str = "Cluster services";
pub const ROW_COUNT: usize = 56;
pub const COL_COUNT: usize = 4;
pub const ROW_ID_BASE: u64 = 7200;
pub const CELL_ID_BASE: u64 = 7300;

const SERVICES: [&str; 14] = [
    "api-gateway",
    "auth-proxy",
    "billing-worker",
    "cache-node",
    "config-store",
    "edge-router",
    "event-ingest",
    "media-transcoder",
    "metrics-db",
    "notify-relay",
    "queue-broker",
    "search-index",
    "session-vault",
    "trace-collector",
];
const SHARDS: [&str; 4] = ["edge", "core", "mesh", "sync"];
const REGIONS: [&str; 4] = ["us-east-1", "us-west-2", "eu-central-1", "ap-southeast-1"];
const STATUSES: [&str; 4] = ["Healthy", "Healthy", "Degraded", "Draining"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceRow {
    pub service: usize,
    pub shard: usize,
    pub region: &'static str,
    pub latency_ms: u16,
    pub status: &'static str,
}

pub const fn service_row(index: usize) -> ServiceRow {
    let service = index % SERVICES.len();
    let shard = (index / SERVICES.len()) % SHARDS.len();
    let region = REGIONS[(index * 3 + shard) % REGIONS.len()];
    let latency_ms = 14 + ((index * 19 + 7) % 120) as u16;
    let status = STATUSES[(index * 5 + 1) % STATUSES.len()];
    ServiceRow {
        service,
        shard,
        region,
        latency_ms,
        status,
    }
}

pub fn service_name(row: ServiceRow) -> String {
    format!("{}-{}", SERVICES[row.service], SHARDS[row.shard])
}

pub fn sorted_row_indices(sort: Option<SortState>) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..ROW_COUNT).collect();
    let Some(sort) = sort else {
        return indices;
    };
    indices.sort_by(|&a, &b| {
        let ra = service_row(a);
        let rb = service_row(b);
        let ord = match sort.column_index {
            0 => service_name(ra).cmp(&service_name(rb)),
            1 => ra.region.cmp(rb.region),
            2 => ra.latency_ms.cmp(&rb.latency_ms),
            3 => ra.status.cmp(rb.status),
            _ => a.cmp(&b),
        }
        .then_with(|| a.cmp(&b));
        match sort.direction {
            SortDirection::Descending => ord.reverse(),
            _ => ord,
        }
    });
    indices
}

pub const fn row_node_id(visual_row: usize) -> NodeId {
    NodeId(ROW_ID_BASE + visual_row as u64)
}

pub const fn cell_node_id(visual_row: usize, col: usize) -> NodeId {
    NodeId(CELL_ID_BASE + (visual_row * COL_COUNT + col) as u64)
}

pub fn row_from_id(id: NodeId) -> Option<usize> {
    let row = id.0.checked_sub(ROW_ID_BASE)? as usize;
    (row < ROW_COUNT).then_some(row)
}

pub fn cell_from_id(id: NodeId) -> Option<DataGridCellCoord> {
    let idx = id.0.checked_sub(CELL_ID_BASE)? as usize;
    let row = idx / COL_COUNT;
    let col = idx % COL_COUNT;
    (row < ROW_COUNT).then_some(DataGridCellCoord { row, col })
}

pub fn owns_node(grid: &DataGrid, id: NodeId) -> bool {
    id == grid.id()
        || id == grid.header_row_id()
        || grid
            .columns()
            .iter()
            .any(|col| col.id == id || col.resize_handle_id == Some(id))
        || row_from_id(id).is_some()
        || cell_from_id(id).is_some()
}

pub fn create_data_grid(
    grid_id: NodeId,
    header_row_id: NodeId,
    col_ids: [NodeId; COL_COUNT],
    resize_ids: [NodeId; COL_COUNT],
) -> DataGrid {
    let cols = vec![
        DataGridColumn::new(col_ids[0], "Service", 168.0)
            .with_resize_handle(resize_ids[0])
            .with_width_bounds(96.0, 320.0),
        DataGridColumn::new(col_ids[1], "Region", 120.0)
            .with_resize_handle(resize_ids[1])
            .with_width_bounds(80.0, 240.0),
        DataGridColumn::new(col_ids[2], "Latency", 96.0)
            .with_resize_handle(resize_ids[2])
            .with_width_bounds(72.0, 200.0),
        DataGridColumn::new(col_ids[3], "Status", 112.0)
            .with_resize_handle(resize_ids[3])
            .with_width_bounds(80.0, 220.0),
    ];
    DataGrid::new(
        grid_id,
        header_row_id,
        cols,
        ROW_COUNT,
        32.0,
        Size {
            width: 496.0,
            height: 192.0,
        },
        SelectionMode::Multiple,
    )
}

pub fn status_text(grid: &DataGrid) -> String {
    let sort_desc = match grid.sort_state() {
        Some(s) => {
            let label = grid
                .columns()
                .get(s.column_index)
                .map_or("Col", |c| c.label.as_ref());
            let dir = match s.direction {
                SortDirection::Ascending => "asc",
                SortDirection::Descending => "desc",
                SortDirection::None => "none",
            };
            format!("{label} ({dir})")
        }
        None => "Unsorted".to_owned(),
    };
    let focus_desc = match grid.focused_header() {
        Some(hid) => {
            let label = grid
                .columns()
                .iter()
                .find(|c| c.id == hid)
                .map_or("Header", |c| c.label.as_ref());
            format!("Header: {label}")
        }
        None => match grid.focused_cell() {
            Some(c) => format!("Cell ({}, {})", c.row + 1, c.col + 1),
            None => "No focus".to_owned(),
        },
    };
    format!(
        "Sort: {sort_desc} · {focus_desc} · Selected {}/{}",
        grid.selected_rows().len(),
        grid.total_rows(),
    )
}

pub fn tab_order(grid: &DataGrid) -> Vec<NodeId> {
    let mut order = Vec::with_capacity(2);
    if let Some(header_id) = grid
        .focused_header()
        .or_else(|| grid.columns().iter().find(|c| c.sortable).map(|c| c.id))
    {
        order.push(header_id);
    }
    if let Some(cell) = grid.focused_cell() {
        order.push(cell_node_id(cell.row, cell.col));
    }
    order
}

pub fn grid_bounds(area: Rect, tokens: &GeistTokens) -> Rect {
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let header_h = f64::from(tokens.ctrl_height);
    let box_w = 508.0_f64.min(area.width).max(240.0_f64.min(area.width));
    let avail_grid_h = (area.height - 2.0 * line_h - 2.0 * gap).max(header_h + 64.0);
    let grid_h = (header_h + 6.0 * header_h + 2.0).min(avail_grid_h);
    let total_h = line_h + gap + grid_h + gap + line_h;
    let x = area.x + ((area.width - box_w) * 0.5).max(0.0);
    let y = area.y + ((area.height - total_h) * 0.5).max(0.0) + line_h + gap;
    Rect {
        x,
        y,
        width: box_w,
        height: grid_h,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mount_data_grid_preview(
    tree: &mut UnstyledTree,
    grid: &DataGrid,
    [label_id, status_id]: [NodeId; 2],
    [vertical_scrollbar, horizontal_scrollbar]: [NodeId; 2],
    scrollbar_dragging: Option<NodeId>,
    focused_node: Option<NodeId>,
    scrollbar_pointer_inside: bool,
    area: Rect,
    scale_factor: f64,
    tokens: &GeistTokens,
) -> DataGridMetrics {
    let line_h = f64::from(tokens.line_height);
    let gap = f64::from(tokens.gap);
    let rect = grid_bounds(area, tokens);

    let label_rect = Rect {
        x: rect.x,
        y: rect.y - gap - line_h,
        width: rect.width,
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

    let order = sorted_row_indices(grid.sort_state());
    let config = DataGridRenderConfig::new(LABEL)
        .with_labelled_by(Some(label_id))
        .with_overflow(DataGridCellOverflow::Wrap)
        .with_scrollbar(
            Some(vertical_scrollbar),
            scrollbar_dragging == Some(vertical_scrollbar),
        )
        .with_horizontal_scrollbar(
            Some(horizontal_scrollbar),
            scrollbar_dragging == Some(horizontal_scrollbar),
        )
        .with_scrollbar_pointer_inside(scrollbar_pointer_inside)
        .with_focused_node(focused_node)
        .with_scale_factor(scale_factor);
    let metrics = mount_data_grid(
        tree,
        grid,
        rect,
        &config,
        row_node_id,
        cell_node_id,
        move |visual_row, col| {
            let row = service_row(order[visual_row]);
            match col {
                0 => Cow::Owned(service_name(row)),
                1 => Cow::Borrowed(row.region),
                2 => Cow::Owned(format!("{} ms", row.latency_ms)),
                _ => Cow::Borrowed(row.status),
            }
        },
        tokens,
    );

    let status = status_text(grid);
    let max_status_w = (area.width - 2.0 * f64::from(tokens.pad_x)).max(rect.width);
    let status_w = rect.width.max(420.0).min(max_status_w);
    let status_rect = Rect {
        x: area.x + ((area.width - status_w) * 0.5).max(0.0),
        y: rect.y + rect.height + gap,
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

pub fn preview_metrics(area: Rect, tokens: &GeistTokens) -> DataGridMetrics {
    data_grid_metrics(grid_bounds(area, tokens), None, tokens)
}

pub fn handle_event(grid: &mut DataGrid, event: &InputEvent, body_height: f64) -> Vec<Effect> {
    grid.handle_event_with_cells(event, body_height, cell_from_id)
}
