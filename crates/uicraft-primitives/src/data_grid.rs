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

    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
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

#[derive(Debug, Clone, Copy)]
struct ColumnResize {
    column: usize,
    pointer_x: f64,
    width: f64,
    scroll_x: f64,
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
    cell_press: PressBehavior,
    focused_header: Option<NodeId>,
    focused_cell: Option<DataGridCellCoord>,
    selection_mode: SelectionMode,
    selected_rows: BTreeSet<usize>,
    selection_anchor: Option<usize>,
    scroll: ScrollModel,
    resizing_col: Option<ColumnResize>,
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
            cell_press: PressBehavior::new(),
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
            resize_drag: DragBehavior::new().with_threshold(2.0),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.grid_id
    }

    pub const fn header_row_id(&self) -> NodeId {
        self.header_row_id
    }

    pub const fn row_height(&self) -> f64 {
        self.row_height
    }

    pub const fn selection_mode(&self) -> SelectionMode {
        self.selection_mode
    }

    pub const fn total_rows(&self) -> usize {
        self.total_rows
    }

    pub fn columns(&self) -> &[DataGridColumn] {
        &self.columns
    }

    pub fn is_resizing(&self) -> bool {
        self.resizing_col.is_some()
    }

    pub fn resizing_column(&self) -> Option<usize> {
        self.resizing_col.map(|resize| resize.column)
    }

    /// A resize handle has moved past the horizontal drag threshold.
    pub fn is_column_dragging(&self) -> bool {
        self.resize_drag.is_dragging()
    }

    pub fn total_width(&self) -> f64 {
        self.columns.iter().map(|c| c.width).sum()
    }

    pub fn column_x(&self, col_idx: usize) -> Option<f64> {
        if col_idx >= self.columns.len() {
            return None;
        }
        Some(self.columns[..col_idx].iter().map(|c| c.width).sum())
    }

    pub const fn scroll_model(&self) -> &ScrollModel {
        &self.scroll
    }

    pub fn is_header_pressed(&self, id: NodeId) -> bool {
        self.header_press.is_pressed(id)
    }

    pub fn pressed_cell(&self) -> Option<NodeId> {
        self.cell_press.pressed()
    }

    pub fn cancel_cell_press(&mut self) -> Vec<Effect> {
        self.cell_press.cancel()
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

    /// Focus a sortable header and reveal its column without moving the body vertically.
    pub fn focus_header(&mut self, id: NodeId) -> Vec<Effect> {
        let Some(index) = self.sortable_column(id) else {
            return Vec::new();
        };
        self.set_focused_header(Some(id));
        let mut effects = self.scroll.scroll_into_view(Rect {
            x: self.column_x(index).unwrap_or(0.0),
            y: self.scroll.offset_y(),
            width: self.columns[index].width.min(self.scroll.viewport().width),
            height: 0.0,
        });
        Self::merge_effects(
            &mut effects,
            vec![Effect::SetFocus(id), Effect::RequestRedraw],
        );
        effects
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

    /// Layout offset for the header, cells and column dividers. Keep the drag's
    /// origin stable even when a narrower column reduces the legal scroll range.
    pub fn content_offset(&self) -> Point {
        let mut offset = self.scroll_offset();
        if let Some(resize) = self.resizing_col {
            offset.x = resize.scroll_x;
        }
        offset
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

    pub fn scroll_to_x(&mut self, offset: f64) -> Vec<Effect> {
        self.scroll.scroll_to(offset, self.scroll.offset_y())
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

    /// Scroll so the vertical scrollbar thumb's top edge sits at `thumb_offset`.
    pub fn scroll_vertical_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        self.scroll
            .scroll_vertical_thumb_to(thumb_offset, track_length, min_thumb)
    }

    pub fn scroll_horizontal_thumb_to(
        &mut self,
        thumb_offset: f64,
        track_length: f64,
        min_thumb: f64,
    ) -> Vec<Effect> {
        self.scroll
            .scroll_horizontal_thumb_to(thumb_offset, track_length, min_thumb)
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
        if self.selection_anchor.is_some_and(|a| a >= total_rows) {
            self.selection_anchor = None;
        }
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

    fn drag_column_to(&mut self, cursor_x: f64) -> Vec<Effect> {
        let Some(resize) = self.resizing_col else {
            return Vec::new();
        };
        let was_dragging = self.resize_drag.is_dragging();
        if self
            .resize_drag
            .pointer_move(Point {
                x: cursor_x,
                y: 0.0,
            })
            .is_none()
        {
            return Vec::new();
        }
        let width = resize.width + (cursor_x - resize.pointer_x);
        let mut effects = self.resize_column(resize.column, width);
        Self::merge_effects(&mut effects, self.scroll_to_x(resize.scroll_x));
        if !was_dragging && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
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

    pub fn select_all(&mut self) -> Vec<Effect> {
        if self.selection_mode != SelectionMode::Multiple || self.total_rows == 0 {
            return Vec::new();
        }
        self.selected_rows.extend(0..self.total_rows);
        self.selection_anchor = Some(0);
        vec![Effect::RequestRedraw]
    }

    pub fn clear_selection(&mut self) -> Vec<Effect> {
        if self.selected_rows.is_empty() {
            self.selection_anchor = None;
            return Vec::new();
        }
        self.selected_rows.clear();
        self.selection_anchor = None;
        vec![Effect::RequestRedraw]
    }

    fn merge_effects(dst: &mut Vec<Effect>, src: Vec<Effect>) {
        for effect in src {
            if !(effect == Effect::RequestRedraw && dst.contains(&Effect::RequestRedraw)) {
                dst.push(effect);
            }
        }
    }

    pub fn focus_cell(&mut self, coord: DataGridCellCoord, viewport_height: f64) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.focused_header.is_some() {
            self.set_focused_header(None);
            effects.push(Effect::RequestRedraw);
        }
        if self.total_rows == 0 || self.columns.is_empty() {
            return effects;
        }
        let row = coord.row.min(self.total_rows - 1);
        let col = coord.col.min(self.columns.len() - 1);
        Self::merge_effects(&mut effects, self.move_focus(row, col, viewport_height));
        effects
    }

    pub fn activate_cell(
        &mut self,
        coord: DataGridCellCoord,
        shift: bool,
        ctrl_toggle: bool,
        viewport_height: f64,
    ) -> Vec<Effect> {
        if self.total_rows == 0 || self.columns.is_empty() {
            let mut effects = Vec::new();
            if self.focused_header.is_some() {
                self.set_focused_header(None);
                effects.push(Effect::RequestRedraw);
            }
            return effects;
        }
        let row = coord.row.min(self.total_rows - 1);
        let col = coord.col.min(self.columns.len() - 1);
        if shift
            && self.selection_mode == SelectionMode::Multiple
            && self.selection_anchor.is_none()
        {
            self.selection_anchor = self.focused_cell.map(|c| c.row);
        }
        let mut effects = self.focus_cell(DataGridCellCoord { row, col }, viewport_height);
        Self::merge_effects(&mut effects, self.select_row(row, shift, ctrl_toggle));
        effects
    }

    fn step_header_focus(&mut self, next_id: Option<NodeId>) -> Vec<Effect> {
        let Some(id) = next_id else {
            return Vec::new();
        };
        if self.focused_header == Some(id) {
            return Vec::new();
        }
        self.focus_header(id)
    }

    fn step_row_focus(
        &mut self,
        cur: DataGridCellCoord,
        next_row: usize,
        shift: bool,
        viewport_height: f64,
    ) -> Vec<Effect> {
        if shift
            && self.selection_mode == SelectionMode::Multiple
            && self.selection_anchor.is_none()
        {
            self.selection_anchor = Some(cur.row);
        }
        let mut effects = self.move_focus(next_row, cur.col, viewport_height);
        if shift && self.selection_mode == SelectionMode::Multiple {
            Self::merge_effects(&mut effects, self.select_row(next_row, true, false));
        }
        effects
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

        let col_x = self.column_x(col).unwrap_or(0.0);
        let col_w = self.columns[col].width;
        let viewport = self.scroll.viewport();
        let mut eff = self.scroll.scroll_into_view(Rect {
            x: col_x,
            y: row as f64 * self.row_height,
            width: col_w.min(viewport.width),
            height: self.row_height.min(viewport.height),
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
                        self.resizing_col = Some(ColumnResize {
                            column: cidx,
                            pointer_x: position.x,
                            width: col.width,
                            scroll_x: self.scroll.offset_x(),
                        });
                        return self.resize_drag.pointer_down(
                            PointerButton::Primary,
                            tid,
                            Point {
                                x: position.x,
                                y: 0.0,
                            },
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
            InputEvent::PointerMoved { position, .. } => self.drag_column_to(position.x),
            InputEvent::PointerUp {
                position,
                button: PointerButton::Primary,
                target,
            } => {
                if self.resizing_col.is_some() {
                    let mut effects = self.drag_column_to(position.x);
                    self.resizing_col = None;
                    Self::merge_effects(
                        &mut effects,
                        self.resize_drag.pointer_up(PointerButton::Primary),
                    );
                    return effects;
                }
                let effects = self
                    .header_press
                    .pointer_up(PointerButton::Primary, *target);
                self.finish_header_press(effects)
            }
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                ..
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                if let Some(resize) = self.resizing_col.take() {
                    let mut effects = self.resize_drag.cancel();
                    Self::merge_effects(
                        &mut effects,
                        self.resize_column(resize.column, resize.width),
                    );
                    Self::merge_effects(&mut effects, self.scroll_to_x(resize.scroll_x));
                    effects
                } else {
                    let mut effects = self.header_press.cancel();
                    Self::merge_effects(&mut effects, self.cell_press.cancel());
                    effects
                }
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if self.focused_header.is_some() => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                let Some(col_idx) = self.focused_header.and_then(|id| self.sortable_column(id))
                else {
                    return Vec::new();
                };
                match key {
                    Key::Enter if !*repeat => self.toggle_sort(col_idx),
                    Key::Space => {
                        self.header_press
                            .key_down(&Key::Space, *repeat, self.focused_header)
                    }
                    Key::ArrowRight => {
                        let next_id = self
                            .columns
                            .iter()
                            .skip(col_idx + 1)
                            .find(|c| c.sortable)
                            .map(|c| c.id);
                        self.step_header_focus(next_id)
                    }
                    Key::ArrowLeft => {
                        let prev_id = self.columns[..col_idx]
                            .iter()
                            .rev()
                            .find(|c| c.sortable)
                            .map(|c| c.id);
                        self.step_header_focus(prev_id)
                    }
                    Key::Home => {
                        let first_id = self.columns.iter().find(|c| c.sortable).map(|c| c.id);
                        self.step_header_focus(first_id)
                    }
                    Key::End => {
                        let last_id = self.columns.iter().rev().find(|c| c.sortable).map(|c| c.id);
                        self.step_header_focus(last_id)
                    }
                    Key::ArrowDown if self.total_rows > 0 => self.focus_cell(
                        DataGridCellCoord {
                            row: 0,
                            col: col_idx,
                        },
                        viewport_height,
                    ),
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp { key: Key::Space } => {
                let effects = self.header_press.key_up(&Key::Space);
                self.finish_header_press(effects)
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused_header.is_none() => {
                if (modifiers.ctrl || modifiers.meta) && !modifiers.alt {
                    return match key {
                        Key::Character(c)
                            if c.eq_ignore_ascii_case("a")
                                && self.selection_mode == SelectionMode::Multiple =>
                        {
                            self.select_all()
                        }
                        Key::Home => self.move_focus(0, 0, viewport_height),
                        Key::End => self.move_focus(
                            self.total_rows.saturating_sub(1),
                            self.columns.len().saturating_sub(1),
                            viewport_height,
                        ),
                        _ => Vec::new(),
                    };
                }
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                let Some(cur) = self.focused_cell else {
                    return Vec::new();
                };
                let page_rows = (viewport_height / self.row_height).floor().max(1.0) as usize;
                match key {
                    Key::ArrowDown => self.step_row_focus(
                        cur,
                        (cur.row + 1).min(self.total_rows.saturating_sub(1)),
                        modifiers.shift,
                        viewport_height,
                    ),
                    Key::ArrowUp => self.step_row_focus(
                        cur,
                        cur.row.saturating_sub(1),
                        modifiers.shift,
                        viewport_height,
                    ),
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
                    Key::Home => self.move_focus(cur.row, 0, viewport_height),
                    Key::End => self.move_focus(
                        cur.row,
                        self.columns.len().saturating_sub(1),
                        viewport_height,
                    ),
                    Key::Space => {
                        if modifiers.shift
                            && self.selection_mode == SelectionMode::Multiple
                            && self.selection_anchor.is_none()
                        {
                            self.selection_anchor = Some(cur.row);
                        }
                        self.select_row(cur.row, modifiers.shift, true)
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => {
                let Some(index) = self.sortable_column(*target) else {
                    return Vec::new();
                };
                match action {
                    SemanticAction::Click => self.toggle_sort(index),
                    SemanticAction::Focus => self.focus_header(*target),
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => {
                self.resizing_col = None;
                let mut effects = self.resize_drag.cancel();
                if self.cancel_header_press() {
                    effects.push(Effect::RequestRedraw);
                }
                Self::merge_effects(&mut effects, self.cell_press.cancel());
                effects
            }
            _ => Vec::new(),
        }
    }

    /// Handle input events with a cell NodeId resolver so body cells support pointer click and
    /// assistive-technology `SemanticAction::{Focus, Click}` directly.
    pub fn handle_event_with_cells(
        &mut self,
        event: &InputEvent,
        viewport_height: f64,
        cell_from_id: impl Fn(NodeId) -> Option<DataGridCellCoord>,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(tid),
                ..
            } => {
                let is_resize = self
                    .columns
                    .iter()
                    .any(|c| c.resize_handle_id == Some(*tid) && c.resizable);
                if !is_resize
                    && self.sortable_column(*tid).is_none()
                    && let Some(coord) = cell_from_id(*tid)
                {
                    if coord.row >= self.total_rows || coord.col >= self.columns.len() {
                        return Vec::new();
                    }
                    let mut effects = self.focus_cell(coord, viewport_height);
                    self.cell_press.pointer_down_into(
                        PointerButton::Primary,
                        Some(*tid),
                        &mut effects,
                    );
                    effects.push(Effect::SetFocus(*tid));
                    return effects;
                }
                let mut effects = self.cell_press.cancel();
                Self::merge_effects(&mut effects, self.handle_event(event, viewport_height));
                effects
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } if self.pressed_cell().is_some() => {
                let mut effects = self.cell_press.pointer_up(PointerButton::Primary, *target);
                if let Some(id) = *target
                    && effects.contains(&Effect::Activated(id))
                    && let Some(coord) = cell_from_id(id)
                {
                    Self::merge_effects(&mut effects, self.select_row(coord.row, false, false));
                }
                effects
            }
            InputEvent::SemanticAction { target, action }
                if self.sortable_column(*target).is_none() =>
            {
                let Some(coord) = cell_from_id(*target) else {
                    return self.handle_event(event, viewport_height);
                };
                if self.total_rows == 0 || self.columns.is_empty() {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => {
                        let mut effects = self.focus_cell(coord, viewport_height);
                        effects.push(Effect::SetFocus(*target));
                        effects
                    }
                    SemanticAction::Click => {
                        let mut effects = self.activate_cell(coord, false, false, viewport_height);
                        effects.push(Effect::SetFocus(*target));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            _ => self.handle_event(event, viewport_height),
        }
    }

    /// Semantics for a column header, including the current sort direction.
    pub fn column_header_semantics(&self, index: usize) -> Option<SemanticsNode> {
        let column = self.columns.get(index)?;
        let header = SemanticsNode::new(column.id, Role::ColumnHeader, column.label.clone())
            .with_focusable(column.sortable)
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

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    fn sample_grid(rows: usize, mode: SelectionMode, viewport: Size) -> DataGrid {
        let cols = vec![
            DataGridColumn::new(NodeId(11), "Service", 120.0)
                .with_resize_handle(NodeId(21))
                .with_width_bounds(60.0, 300.0),
            DataGridColumn::new(NodeId(12), "Region", 100.0)
                .with_resize_handle(NodeId(22))
                .with_sortable(false)
                .with_resizable(false),
            DataGridColumn::new(NodeId(13), "Latency", 90.0)
                .with_resize_handle(NodeId(23))
                .with_width_bounds(50.0, 220.0),
            DataGridColumn::new(NodeId(14), "Status", 110.0).with_resize_handle(NodeId(24)),
        ];
        DataGrid::new(NodeId(1), NodeId(2), cols, rows, 32.0, viewport, mode)
    }

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    fn cell_id(row: usize, col: usize) -> NodeId {
        NodeId(1_000 + (row * 4 + col) as u64)
    }

    fn cell_from_id(id: NodeId) -> Option<DataGridCellCoord> {
        let idx = id.0.checked_sub(1_000)? as usize;
        let row = idx / 4;
        let col = idx % 4;
        (row < 20).then_some(DataGridCellCoord { row, col })
    }

    #[test]
    fn accessors_and_2d_scroll_into_view_track_geometry() {
        let mut grid = sample_grid(
            20,
            SelectionMode::Multiple,
            Size {
                width: 200.0,
                height: 96.0,
            },
        );
        assert_eq!(grid.header_row_id(), NodeId(2));
        assert_eq!(grid.row_height(), 32.0);
        assert_eq!(grid.selection_mode(), SelectionMode::Multiple);
        assert_eq!(grid.total_width(), 420.0);
        assert_eq!(grid.column_x(0), Some(0.0));
        assert_eq!(grid.column_x(1), Some(120.0));
        assert_eq!(grid.column_x(2), Some(220.0));
        assert_eq!(grid.column_x(3), Some(310.0));
        assert_eq!(grid.column_x(4), None);
        assert!(!grid.columns()[1].resizable);
        assert!(!grid.is_resizing());
        assert_eq!(grid.resizing_column(), None);

        // Moving to col 3 scrolls horizontally to reveal x=310..420 inside 200px viewport.
        let eff = grid.focus_cell(DataGridCellCoord { row: 4, col: 3 }, 96.0);
        assert!(eff.contains(&Effect::RequestRedraw));
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 4, col: 3 })
        );
        assert_eq!(grid.scroll_offset().x, 220.0);
        assert_eq!(grid.scroll_offset().y, 64.0);

        // Non-resizable column ignores resize_column and handle pointer_down.
        assert!(grid.resize_column(1, 180.0).is_empty());
        assert_eq!(grid.columns()[1].width, 100.0);
        assert!(
            grid.handle_event(
                &InputEvent::PointerDown {
                    position: Point { x: 220.0, y: 10.0 },
                    button: PointerButton::Primary,
                    target: Some(NodeId(22)),
                },
                96.0,
            )
            .is_empty()
        );
        assert!(!grid.is_resizing());
    }

    #[test]
    fn header_navigation_and_arrow_down_transition_into_body_cells() {
        let mut grid = sample_grid(
            12,
            SelectionMode::Multiple,
            Size {
                width: 200.0,
                height: 160.0,
            },
        );
        grid.set_focused_header(Some(NodeId(11)));
        assert_eq!(grid.focused_header(), Some(NodeId(11)));

        // ArrowLeft at first sortable header clamps and does not wrap.
        assert!(
            grid.handle_event(&key_down(Key::ArrowLeft, Modifiers::default()), 160.0)
                .is_empty()
        );
        assert_eq!(grid.focused_header(), Some(NodeId(11)));

        // ArrowRight skips non-sortable column 1 (NodeId(12)) and lands on column 2 (NodeId(13)).
        let eff = grid.handle_event(&key_down(Key::ArrowRight, Modifiers::default()), 160.0);
        assert!(eff.contains(&Effect::SetFocus(NodeId(13))));
        assert!(eff.contains(&Effect::RequestRedraw));
        assert_eq!(grid.focused_header(), Some(NodeId(13)));
        assert_eq!(grid.scroll_offset().x, 110.0);

        // End jumps to last sortable column (NodeId(14)); ArrowRight clamps there.
        let eff = grid.handle_event(&key_down(Key::End, Modifiers::default()), 160.0);
        assert!(eff.contains(&Effect::SetFocus(NodeId(14))));
        assert_eq!(grid.focused_header(), Some(NodeId(14)));
        assert_eq!(grid.scroll_offset().x, 220.0);
        assert!(
            grid.handle_event(&key_down(Key::ArrowRight, Modifiers::default()), 160.0)
                .is_empty()
        );

        // Home returns to first sortable column (NodeId(11)).
        let eff = grid.handle_event(&key_down(Key::Home, Modifiers::default()), 160.0);
        assert!(eff.contains(&Effect::SetFocus(NodeId(11))));
        assert_eq!(grid.focused_header(), Some(NodeId(11)));
        assert_eq!(grid.scroll_offset().x, 0.0);

        // Move back to column 2 (NodeId(13)), sort via Enter & Space, then ArrowDown into row 0 col 2.
        let _ = grid.handle_event(&key_down(Key::ArrowRight, Modifiers::default()), 160.0);
        let eff = grid.handle_event(&key_down(Key::Enter, Modifiers::default()), 160.0);
        assert!(eff.contains(&Effect::Activated(NodeId(13))));
        assert_eq!(
            grid.sort_state(),
            Some(SortState {
                column_index: 2,
                direction: SortDirection::Ascending,
            })
        );

        let _ = grid.handle_event(&key_down(Key::Space, Modifiers::default()), 160.0);
        assert!(grid.is_header_pressed(NodeId(13)));
        let _ = grid.handle_event(&InputEvent::KeyUp { key: Key::Space }, 160.0);
        assert_eq!(
            grid.sort_state(),
            Some(SortState {
                column_index: 2,
                direction: SortDirection::Descending,
            })
        );

        let eff = grid.handle_event(&key_down(Key::ArrowDown, Modifiers::default()), 160.0);
        assert!(eff.contains(&Effect::RequestRedraw));
        assert_eq!(grid.focused_header(), None);
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 0, col: 2 })
        );

        grid.set_viewport(Size {
            width: 90.0,
            height: 160.0,
        });
        let _ = grid.focus_header(NodeId(14));
        assert_eq!(grid.scroll_offset().x, 310.0);
        let _ = grid.focus_header(NodeId(14));
        assert_eq!(grid.scroll_offset().x, 310.0);
    }

    #[test]
    fn shift_arrows_and_ctrl_a_select_and_clear_with_modifier_guards() {
        let mut grid = sample_grid(
            8,
            SelectionMode::Multiple,
            Size {
                width: 480.0,
                height: 160.0,
            },
        );
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };

        // Start at row 2 with no selection_anchor -> Shift+ArrowDown anchors at row 2 and selects 2..=3.
        let _ = grid.focus_cell(DataGridCellCoord { row: 2, col: 1 }, 160.0);
        let _ = grid.handle_event(&key_down(Key::ArrowDown, shift), 160.0);
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 3, col: 1 })
        );
        assert_eq!(
            grid.selected_rows().iter().copied().collect::<Vec<_>>(),
            vec![2, 3]
        );

        let _ = grid.handle_event(&key_down(Key::ArrowDown, shift), 160.0);
        assert_eq!(
            grid.selected_rows().iter().copied().collect::<Vec<_>>(),
            vec![2, 3, 4]
        );

        // Shift+ArrowUp shrinks back to 2..=3.
        let _ = grid.handle_event(&key_down(Key::ArrowUp, shift), 160.0);
        assert_eq!(
            grid.selected_rows().iter().copied().collect::<Vec<_>>(),
            vec![2, 3]
        );

        // Ctrl+ArrowDown / Alt+Space / Ctrl+Space must be ignored.
        assert!(
            grid.handle_event(&key_down(Key::ArrowDown, ctrl), 160.0)
                .is_empty()
        );
        assert!(
            grid.handle_event(&key_down(Key::Space, ctrl), 160.0)
                .is_empty()
        );
        assert!(
            grid.handle_event(&key_down(Key::Space, alt), 160.0)
                .is_empty()
        );
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 3, col: 1 })
        );

        // Ctrl+A selects all 0..8; clear_selection empties it.
        let eff = grid.handle_event(&key_down(Key::Character("a".into()), ctrl), 160.0);
        assert!(eff.contains(&Effect::RequestRedraw));
        assert_eq!(grid.selected_rows().len(), 8);
        assert!(grid.clear_selection().contains(&Effect::RequestRedraw));
        assert!(grid.selected_rows().is_empty());
        assert!(grid.clear_selection().is_empty());

        // Single selection mode ignores Ctrl+A and Shift range extension.
        let mut single = sample_grid(
            5,
            SelectionMode::Single,
            Size {
                width: 480.0,
                height: 160.0,
            },
        );
        assert!(single.select_all().is_empty());
        let _ = single.handle_event(&key_down(Key::ArrowDown, shift), 160.0);
        assert_eq!(
            single.focused_cell(),
            Some(DataGridCellCoord { row: 1, col: 0 })
        );
        assert!(single.selected_rows().is_empty());
    }

    #[test]
    fn escape_restores_width_on_resize_and_window_blur_cleans_up() {
        let mut grid = sample_grid(
            8,
            SelectionMode::Multiple,
            Size {
                width: 480.0,
                height: 160.0,
            },
        );
        let initial_w = grid.columns()[0].width;
        let down = grid.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 120.0, y: 10.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(21)),
            },
            160.0,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(21))));
        assert!(grid.is_resizing());
        assert_eq!(grid.resizing_column(), Some(0));

        let _ = grid.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 210.0, y: 10.0 },
                target: None,
            },
            160.0,
        );
        assert_eq!(grid.columns()[0].width, 210.0);

        // Escape cancels resize, restores start_width, releases capture, and emits ValueChanged + RequestRedraw.
        let esc = grid.handle_event(&key_down(Key::Escape, Modifiers::default()), 160.0);
        assert_eq!(grid.columns()[0].width, initial_w);
        assert!(!grid.is_resizing());
        assert_eq!(grid.resizing_column(), None);
        assert!(esc.contains(&Effect::ReleasePointer(NodeId(21))));
        assert!(esc.contains(&Effect::ValueChanged {
            target: NodeId(11),
            value: initial_w,
        }));
        assert!(esc.contains(&Effect::RequestRedraw));

        // WindowFocused(false) cleans up active resize drag and pressed header.
        let _ = grid.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 120.0, y: 10.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(21)),
            },
            160.0,
        );
        assert!(grid.is_resizing());
        let blur = grid.handle_event(&InputEvent::WindowFocused(false), 160.0);
        assert!(!grid.is_resizing());
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(21))));

        grid.set_focused_header(Some(NodeId(11)));
        let _ = grid.handle_event(&key_down(Key::Space, Modifiers::default()), 160.0);
        assert!(grid.is_header_pressed(NodeId(11)));
        let blur2 = grid.handle_event(&InputEvent::WindowFocused(false), 160.0);
        assert!(!grid.is_header_pressed(NodeId(11)));
        assert!(blur2.contains(&Effect::RequestRedraw));
    }

    #[test]
    fn handle_event_with_cells_supports_pointer_and_semantic_actions() {
        let mut grid = sample_grid(
            12,
            SelectionMode::Multiple,
            Size {
                width: 480.0,
                height: 160.0,
            },
        );
        grid.set_focused_header(Some(NodeId(11)));

        // A pointer press moves cell focus. Release on the cell commits row selection.
        let target_cell = cell_id(3, 2);
        let eff = grid.handle_event_with_cells(
            &InputEvent::PointerDown {
                position: Point { x: 250.0, y: 120.0 },
                button: PointerButton::Primary,
                target: Some(target_cell),
            },
            160.0,
            cell_from_id,
        );
        assert_eq!(grid.focused_header(), None);
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 3, col: 2 })
        );
        assert!(!grid.is_row_selected(3));
        assert_eq!(grid.pressed_cell(), Some(target_cell));
        assert!(eff.contains(&Effect::SetFocus(target_cell)));
        grid.handle_event_with_cells(
            &InputEvent::PointerUp {
                position: Point { x: 250.0, y: 120.0 },
                button: PointerButton::Primary,
                target: Some(target_cell),
            },
            160.0,
            cell_from_id,
        );
        assert!(grid.is_row_selected(3));
        assert_eq!(grid.pressed_cell(), None);

        // SemanticAction::Focus moves focus without changing selection.
        let focus_cell = cell_id(6, 1);
        let eff = grid.handle_event_with_cells(
            &InputEvent::SemanticAction {
                target: focus_cell,
                action: SemanticAction::Focus,
            },
            160.0,
            cell_from_id,
        );
        assert_eq!(
            grid.focused_cell(),
            Some(DataGridCellCoord { row: 6, col: 1 })
        );
        assert!(grid.is_row_selected(3));
        assert!(!grid.is_row_selected(6));
        assert!(eff.contains(&Effect::SetFocus(focus_cell)));

        // SemanticAction::Click focuses and selects row 6.
        let eff = grid.handle_event_with_cells(
            &InputEvent::SemanticAction {
                target: focus_cell,
                action: SemanticAction::Click,
            },
            160.0,
            cell_from_id,
        );
        assert!(grid.is_row_selected(6));
        assert!(!grid.is_row_selected(3));
        assert!(eff.contains(&Effect::SetFocus(focus_cell)));

        // Modifier chords on header are ignored.
        grid.set_focused_header(Some(NodeId(11)));
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert!(
            grid.handle_event_with_cells(&key_down(Key::ArrowRight, ctrl), 160.0, cell_from_id)
                .is_empty()
        );
        assert!(
            grid.handle_event_with_cells(&key_down(Key::Enter, ctrl), 160.0, cell_from_id)
                .is_empty()
        );
        assert_eq!(grid.focused_header(), Some(NodeId(11)));
        assert_eq!(grid.sort_state(), None);
    }
}
