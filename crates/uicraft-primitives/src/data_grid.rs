//! Primitive `DataGrid` / `DataTable` chuẩn Desktop & **WAI-ARIA APG Data Grid**:
//! - **Ảo hóa $O(1)$ cho 100.000+ dòng × nhiều cột**: không cấp phát state cho các dòng ẩn,
//!   tính dải dòng hiển thị bằng [`virtual_visible_range`] kết hợp [`ScrollModel`].
//! - **Sắp xếp cột (`SortDirection`)**: xoay vòng `None -> Ascending -> Descending -> None`.
//! - **Thay đổi độ rộng cột (`Column Resize`)**: kéo mép cột (Pointer Capture) kẹp trong `[min_width, max_width]`.
//! - **Chọn dòng (`Single` / `Multiple` + `Shift` Range Select)** lưu gọn trong `BTreeSet<usize>`.
//! - **Điều hướng ô 2D (`↑/↓/←/→/PageUp/PageDown/Home/End/Ctrl+Home/Ctrl+End`)** tự động `scroll_into_view`!
//! - **Auto-Semantics chuẩn WAI-ARIA 1.2**: chỉ xuất `Role::GridRow`/`Role::GridCell` cho đúng
//!   dải dòng đang hiển thị kèm `pos_in_set` (1-based) & `set_size = total_rows`!
//!
//! Spec: W3C WAI-ARIA APG Data Grid & Sortable Table Patterns

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;

use uicraft_behaviors::{
    ColumnSortDirection, DragBehavior, Effect, InputEvent, Key, NodeId, Point, PointerButton,
    PressBehavior, Rect, Role, ScrollModel, SelectionMode, SemanticAction, SemanticsNode, Size,
    virtual_visible_range,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortDirection {
    #[default]
    None,
    Ascending,
    Descending,
}

impl SortDirection {
    pub const fn cycle(self) -> Self {
        match self {
            Self::None => Self::Ascending,
            Self::Ascending => Self::Descending,
            Self::Descending => Self::None,
        }
    }

    pub const fn aria_label(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Ascending => Some("ascending"),
            Self::Descending => Some("descending"),
        }
    }
}

/// Định nghĩa 1 cột trong [`DataGrid`].
#[derive(Debug, Clone)]
pub struct DataGridColumn {
    pub id: NodeId,
    /// `NodeId` cho tay cầm kéo đổi độ rộng cột (nếu `resizable == true`).
    pub resize_handle_id: Option<NodeId>,
    pub label: Cow<'static, str>,
    pub width: f64,
    pub min_width: f64,
    pub max_width: f64,
    pub sortable: bool,
    pub resizable: bool,
}

impl DataGridColumn {
    pub fn new(id: NodeId, label: impl Into<Cow<'static, str>>, width: f64) -> Self {
        Self {
            id,
            resize_handle_id: None,
            label: label.into(),
            width: width.max(24.0),
            min_width: 48.0,
            max_width: 800.0,
            sortable: true,
            resizable: true,
        }
    }

    pub fn with_resize_handle(mut self, handle_id: NodeId) -> Self {
        self.resize_handle_id = Some(handle_id);
        self
    }

    pub fn with_width_bounds(mut self, min_width: f64, max_width: f64) -> Self {
        self.min_width = min_width.max(16.0);
        self.max_width = max_width.max(self.min_width);
        self.width = self.width.clamp(self.min_width, self.max_width);
        self
    }

    pub fn with_sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }
}

/// Trạng thái sắp xếp đang kích hoạt của [`DataGrid`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub column_index: usize,
    pub direction: SortDirection,
}

/// Tọa độ ô đang nhận tiêu điểm (0-based `row`, `col`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataGridCellCoord {
    pub row: usize,
    pub col: usize,
}

/// Bảng dữ liệu ảo hóa hiệu năng cao cho 100.000+ dòng × nhiều cột.
#[derive(Debug, Clone)]
pub struct DataGrid {
    grid_id: NodeId,
    header_row_id: NodeId,
    columns: Vec<DataGridColumn>,
    total_rows: usize,
    row_height: f64,
    sort: Option<SortState>,
    header_press: PressBehavior,
    focused_header: Option<NodeId>,
    focused_cell: Option<DataGridCellCoord>,
    selection_mode: SelectionMode,
    selected_rows: BTreeSet<usize>,
    selection_anchor: Option<usize>,
    scroll: ScrollModel,
    resizing_col: Option<(usize, f64, f64)>, // (col_idx, start_x, start_width)
    resize_drag: DragBehavior,
}

impl DataGrid {
    pub fn new(
        grid_id: NodeId,
        header_row_id: NodeId,
        columns: Vec<DataGridColumn>,
        total_rows: usize,
        row_height: f64,
        viewport: Size,
        selection_mode: SelectionMode,
    ) -> Self {
        let row_height = row_height.max(1.0);
        let content_w: f64 = columns.iter().map(|c| c.width).sum();
        let content_h = total_rows as f64 * row_height;
        let focused_cell = if total_rows > 0 && !columns.is_empty() {
            Some(DataGridCellCoord { row: 0, col: 0 })
        } else {
            None
        };
        Self {
            grid_id,
            header_row_id,
            columns,
            total_rows,
            row_height,
            sort: None,
            header_press: PressBehavior::new(),
            focused_header: None,
            focused_cell,
            selection_mode,
            selected_rows: BTreeSet::new(),
            selection_anchor: None,
            scroll: ScrollModel::new(
                grid_id,
                viewport,
                Size {
                    width: content_w,
                    height: content_h,
                },
            ),
            resizing_col: None,
            resize_drag: DragBehavior::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.grid_id
    }

    pub const fn total_rows(&self) -> usize {
        self.total_rows
    }

    pub fn columns(&self) -> &[DataGridColumn] {
        &self.columns
    }

    pub fn is_header_pressed(&self, id: NodeId) -> bool {
        self.header_press.is_pressed(id)
    }

    pub fn cancel_header_press(&mut self) -> bool {
        !self.header_press.cancel().is_empty()
    }

    pub const fn focused_header(&self) -> Option<NodeId> {
        self.focused_header
    }

    /// Synchronize the focused sort control when focus moves within the host UI.
    pub fn set_focused_header(&mut self, target: Option<NodeId>) {
        let target = target.filter(|id| self.sortable_column(*id).is_some());
        if self.focused_header != target {
            self.focused_header = target;
            self.cancel_header_press();
        }
    }

    pub const fn sort_state(&self) -> Option<SortState> {
        self.sort
    }

    pub const fn focused_cell(&self) -> Option<DataGridCellCoord> {
        self.focused_cell
    }

    pub fn selected_rows(&self) -> &BTreeSet<usize> {
        &self.selected_rows
    }

    pub fn is_row_selected(&self, row: usize) -> bool {
        self.selected_rows.contains(&row)
    }

    pub fn scroll_offset(&self) -> Point {
        Point {
            x: self.scroll.offset_x(),
            y: self.scroll.offset_y(),
        }
    }

    pub fn max_scroll_y(&self) -> f64 {
        self.scroll.max_scroll_y()
    }

    pub fn scroll_to_y(&mut self, offset: f64) -> Vec<Effect> {
        if !offset.is_finite() {
            return Vec::new();
        }
        self.scroll.scroll_to(self.scroll.offset_x(), offset)
    }

    /// Compute the scrollbar thumb from the grid's current body viewport and scroll offset.
    pub fn vertical_thumb(&self, track_length: f64, min_thumb: f64) -> Option<(f64, f64)> {
        self.scroll.vertical_thumb(track_length, min_thumb)
    }

    /// Apply a pointer delta governed by the same track and thumb dimensions used for painting.
    pub fn drag_vertical_thumb(
        &mut self,
        delta: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        self.scroll
            .drag_vertical_thumb(delta, track_length, min_thumb)
    }

    /// Dải dòng đang hiển thị trong viewport tính bằng $O(1)$ — dùng cho ảo hóa 100k+ dòng!
    pub fn visible_row_range(&self, viewport_height: f64, overscan: usize) -> Range<usize> {
        virtual_visible_range(
            self.total_rows,
            self.row_height,
            self.scroll.offset_y(),
            viewport_height,
            overscan,
        )
    }

    /// Cập nhật tổng số dòng (tự điều chỉnh thanh cuộn và vùng chọn hợp lệ).
    pub fn set_total_rows(&mut self, total_rows: usize) {
        self.total_rows = total_rows;
        self.selected_rows.retain(|&r| r < total_rows);
        self.focused_cell = if total_rows == 0 || self.columns.is_empty() {
            None
        } else {
            let cell = self
                .focused_cell
                .unwrap_or(DataGridCellCoord { row: 0, col: 0 });
            Some(DataGridCellCoord {
                row: cell.row.min(total_rows - 1),
                ..cell
            })
        };
        self.set_viewport(self.scroll.viewport());
    }

    /// Update the body viewport after layout and clamp the scroll offset to fit it.
    pub fn set_viewport(&mut self, viewport: Size) {
        let content_w: f64 = self.columns.iter().map(|c| c.width).sum();
        let content_h = self.total_rows as f64 * self.row_height;
        let _ = self.scroll.set_sizes(
            viewport,
            Size {
                width: content_w,
                height: content_h,
            },
        );
    }

    /// Xoay vòng trạng thái sắp xếp cho cột `col_idx`.
    pub fn toggle_sort(&mut self, col_idx: usize) -> Vec<Effect> {
        let Some(col) = self.columns.get(col_idx) else {
            return Vec::new();
        };
        if !col.sortable {
            return Vec::new();
        }
        let next_dir = match self.sort {
            Some(s) if s.column_index == col_idx => s.direction.cycle(),
            _ => SortDirection::Ascending,
        };
        self.sort = if next_dir == SortDirection::None {
            None
        } else {
            Some(SortState {
                column_index: col_idx,
                direction: next_dir,
            })
        };
        vec![Effect::Activated(col.id), Effect::RequestRedraw]
    }

    fn sortable_column(&self, id: NodeId) -> Option<usize> {
        self.columns
            .iter()
            .position(|column| column.id == id && column.sortable)
    }

    fn finish_header_press(&mut self, effects: Vec<Effect>) -> Vec<Effect> {
        let column = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => self.sortable_column(*id),
            _ => None,
        });
        if let Some(index) = column {
            self.toggle_sort(index)
        } else {
            effects
        }
    }

    /// Đổi độ rộng cột `col_idx` (tự kẹp trong `[min_width, max_width]`).
    pub fn resize_column(&mut self, col_idx: usize, new_width: f64) -> Vec<Effect> {
        let Some(col) = self.columns.get_mut(col_idx) else {
            return Vec::new();
        };
        if !col.resizable {
            return Vec::new();
        }
        let clamped = new_width.clamp(col.min_width, col.max_width);
        if (col.width - clamped).abs() < f64::EPSILON {
            return Vec::new();
        }
        let col_id = col.id;
        col.width = clamped;
        self.set_viewport(self.scroll.viewport());
        vec![
            Effect::ValueChanged {
                target: col_id,
                value: clamped,
            },
            Effect::RequestRedraw,
        ]
    }

    /// Chọn dòng theo chế độ `Single` / `Multiple` (hỗ trợ `shift` range select và `ctrl_toggle`).
    pub fn select_row(&mut self, row: usize, shift: bool, ctrl_toggle: bool) -> Vec<Effect> {
        if row >= self.total_rows {
            return Vec::new();
        }
        match self.selection_mode {
            SelectionMode::Single => {
                self.selected_rows.clear();
                self.selected_rows.insert(row);
                self.selection_anchor = Some(row);
            }
            SelectionMode::Multiple => {
                if shift && let Some(anchor) = self.selection_anchor {
                    let lo = anchor.min(row);
                    let hi = anchor.max(row);
                    if !ctrl_toggle {
                        self.selected_rows.clear();
                    }
                    for r in lo..=hi {
                        self.selected_rows.insert(r);
                    }
                } else if ctrl_toggle {
                    if !self.selected_rows.remove(&row) {
                        self.selected_rows.insert(row);
                    }
                    self.selection_anchor = Some(row);
                } else {
                    self.selected_rows.clear();
                    self.selected_rows.insert(row);
                    self.selection_anchor = Some(row);
                }
            }
        }
        vec![Effect::RequestRedraw]
    }

    fn move_focus(
        &mut self,
        next_row: usize,
        next_col: usize,
        viewport_height: f64,
    ) -> Vec<Effect> {
        if self.total_rows == 0 || self.columns.is_empty() {
            return Vec::new();
        }
        let row = next_row.min(self.total_rows - 1);
        let col = next_col.min(self.columns.len() - 1);
        self.focused_cell = Some(DataGridCellCoord { row, col });

        let mut eff = self.scroll.scroll_into_view(Rect {
            x: 0.0,
            y: row as f64 * self.row_height,
            width: 1.0,
            height: self.row_height,
        });
        let _ = viewport_height;
        eff.push(Effect::RequestRedraw);
        eff
    }

    /// Xử lý sự kiện chuột (sort header, kéo resize cột, cuộn bánh xe) và phím điều hướng 2D.
    pub fn handle_event(&mut self, event: &InputEvent, viewport_height: f64) -> Vec<Effect> {
        match event {
            InputEvent::PointerWheel {
                delta_x, delta_y, ..
            } => self.scroll.scroll_by(-*delta_x, -*delta_y),
            InputEvent::PointerDown {
                position,
                button: PointerButton::Primary,
                target,
            } => {
                let mut effects = Vec::new();
                if let Some(tid) = *target {
                    // 1. Bắt đầu kéo resize cột?
                    if let Some((cidx, col)) = self
                        .columns
                        .iter()
                        .enumerate()
                        .find(|(_, c)| c.resize_handle_id == Some(tid) && c.resizable)
                    {
                        self.resizing_col = Some((cidx, position.x, col.width));
                        return self.resize_drag.pointer_down(
                            PointerButton::Primary,
                            tid,
                            *position,
                        );
                    }
                    if self.sortable_column(tid).is_some() {
                        self.set_focused_header(Some(tid));
                        effects.push(Effect::SetFocus(tid));
                        self.header_press.pointer_down_into(
                            PointerButton::Primary,
                            Some(tid),
                            &mut effects,
                        );
                        return effects;
                    }
                }
                self.header_press.pointer_down(PointerButton::Primary, None)
            }
            InputEvent::PointerMoved { position, .. } => {
                if let Some((cidx, start_x, start_w)) = self.resizing_col
                    && self.resize_drag.pointer_move(*position).is_some()
                {
                    return self.resize_column(cidx, start_w + (position.x - start_x));
                }
                Vec::new()
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if self.resizing_col.take().is_some() {
                    return self.resize_drag.pointer_up(PointerButton::Primary);
                }
                let effects = self
                    .header_press
                    .pointer_up(PointerButton::Primary, *target);
                self.finish_header_press(effects)
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => self.header_press.cancel(),
            InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                ..
            } => self
                .focused_header
                .and_then(|id| self.sortable_column(id))
                .map_or_else(Vec::new, |index| self.toggle_sort(index)),
            InputEvent::KeyDown {
                key: Key::Space,
                repeat,
                ..
            } if self.focused_header.is_some() => {
                self.header_press
                    .key_down(&Key::Space, *repeat, self.focused_header)
            }
            InputEvent::KeyUp { key: Key::Space } => {
                let effects = self.header_press.key_up(&Key::Space);
                self.finish_header_press(effects)
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused_header.is_none() => {
                let Some(cur) = self.focused_cell else {
                    return Vec::new();
                };
                let page_rows = (viewport_height / self.row_height).floor().max(1.0) as usize;
                match key {
                    Key::ArrowDown => self.move_focus(cur.row + 1, cur.col, viewport_height),
                    Key::ArrowUp => {
                        self.move_focus(cur.row.saturating_sub(1), cur.col, viewport_height)
                    }
                    Key::ArrowRight => self.move_focus(cur.row, cur.col + 1, viewport_height),
                    Key::ArrowLeft => {
                        self.move_focus(cur.row, cur.col.saturating_sub(1), viewport_height)
                    }
                    Key::PageDown => {
                        self.move_focus(cur.row.saturating_add(page_rows), cur.col, viewport_height)
                    }
                    Key::PageUp => {
                        self.move_focus(cur.row.saturating_sub(page_rows), cur.col, viewport_height)
                    }
                    Key::Home if modifiers.ctrl => self.move_focus(0, 0, viewport_height),
                    Key::End if modifiers.ctrl => self.move_focus(
                        self.total_rows.saturating_sub(1),
                        self.columns.len().saturating_sub(1),
                        viewport_height,
                    ),
                    Key::Home => self.move_focus(cur.row, 0, viewport_height),
                    Key::End => self.move_focus(
                        cur.row,
                        self.columns.len().saturating_sub(1),
                        viewport_height,
                    ),
                    Key::Space => self.select_row(cur.row, modifiers.shift, true),
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => {
                let Some(index) = self.sortable_column(*target) else {
                    return Vec::new();
                };
                match action {
                    SemanticAction::Click => self.toggle_sort(index),
                    SemanticAction::Focus => {
                        self.set_focused_header(Some(*target));
                        vec![Effect::SetFocus(*target), Effect::RequestRedraw]
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => {
                self.resizing_col = None;
                let mut effects = self.resize_drag.cancel();
                if self.cancel_header_press() {
                    effects.push(Effect::RequestRedraw);
                }
                effects
            }
            _ => Vec::new(),
        }
    }

    /// Semantics for a column header, including the current sort direction.
    pub fn column_header_semantics(&self, index: usize) -> Option<SemanticsNode> {
        let column = self.columns.get(index)?;
        let header = SemanticsNode::new(column.id, Role::ColumnHeader, column.label.clone())
            .with_pos_in_set(index + 1)
            .with_set_size(self.columns.len());
        let direction = self
            .sort
            .filter(|state| state.column_index == index)
            .map(|state| state.direction);
        Some(match direction {
            Some(SortDirection::Ascending) => header
                .with_sort_direction(ColumnSortDirection::Ascending)
                .with_value_text("ascending"),
            Some(SortDirection::Descending) => header
                .with_sort_direction(ColumnSortDirection::Descending)
                .with_value_text("descending"),
            _ => header,
        })
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 chỉ cho **Header + dải dòng đang hiển thị** (ảo hóa $O(1)$!).
    /// Đảm bảo 0 vi phạm `audit_semantics_tree()` kể cả khi `total_rows = 100_000`.
    #[allow(clippy::too_many_arguments)]
    pub fn semantics_nodes(
        &self,
        grid_label: impl Into<Cow<'static, str>>,
        grid_bounds: Rect,
        viewport_height: f64,
        row_node_id: impl Fn(usize) -> NodeId,
        cell_node_id: impl Fn(usize, usize) -> NodeId,
        cell_label: impl Fn(usize, usize) -> Cow<'static, str>,
    ) -> Vec<SemanticsNode> {
        let visible = self.visible_row_range(viewport_height, 0);
        let col_count = self.columns.len();
        let mut nodes = Vec::with_capacity(2 + col_count + visible.len() * (1 + col_count));

        let mut grid_children = Vec::with_capacity(1 + visible.len());
        grid_children.push(self.header_row_id);
        for r in visible.clone() {
            grid_children.push(row_node_id(r));
        }

        nodes.push(
            SemanticsNode::new(self.grid_id, Role::Grid, grid_label)
                .with_bounds(grid_bounds)
                .with_multiselectable(self.selection_mode == SelectionMode::Multiple)
                .with_set_size(self.total_rows)
                .with_children(grid_children),
        );

        // Header Row + ColumnHeaders
        nodes.push(
            SemanticsNode::new(self.header_row_id, Role::GridRow, "Header")
                .with_children(self.columns.iter().map(|c| c.id)),
        );
        nodes.extend((0..col_count).filter_map(|index| self.column_header_semantics(index)));

        // Các dòng đang hiển thị (1-based `aria-posinset` trên tổng `total_rows`!)
        for r in visible {
            let rid = row_node_id(r);
            nodes.push(
                SemanticsNode::new(rid, Role::GridRow, format!("Row {}", r + 1))
                    .with_selected(self.is_row_selected(r))
                    .with_pos_in_set(r + 1)
                    .with_set_size(self.total_rows)
                    .with_children((0..col_count).map(|c| cell_node_id(r, c))),
            );
            for c in 0..col_count {
                nodes.push(
                    SemanticsNode::new(cell_node_id(r, c), Role::GridCell, cell_label(r, c))
                        .with_pos_in_set(c + 1)
                        .with_set_size(col_count),
                );
            }
        }

        nodes
    }
}
