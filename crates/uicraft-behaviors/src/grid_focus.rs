//! Behavior `GridFocus`: Điều hướng focus 2 chiều `(row, col)` cho `Calendar`, `DataTable`,
//! `ColorSwatches`... hỗ trợ `↑/↓/←/→`, `Home`/`End` (đầu/cuối hàng), `Ctrl+Home`/`Ctrl+End`
//! (đầu/cuối lưới), `PageUp`/`PageDown`, và tự động bỏ qua các ô bị `disabled`.
//!
//! Spec: W3C WAI-ARIA APG Grid 2D Keyboard Navigation

use crate::{Effect, Key, Modifiers, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCell {
    pub id: NodeId,
    pub row: usize,
    pub col: usize,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct GridFocus {
    cells: Vec<GridCell>,
    focused: Option<NodeId>,
    page_size: usize,
}

impl GridFocus {
    pub fn new(cells: Vec<GridCell>, page_size: usize) -> Self {
        Self {
            cells,
            focused: None,
            page_size: page_size.max(1),
        }
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn set_cells(&mut self, cells: Vec<GridCell>) {
        self.cells = cells;
        if let Some(cur) = self.focused
            && !self.is_enabled(cur)
        {
            self.focused = self.first_enabled().map(|c| c.id);
        }
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let valid = target.filter(|id| self.is_enabled(*id));
        if self.focused == valid {
            return Vec::new();
        }
        self.focused = valid;
        match valid {
            Some(id) => vec![Effect::SetFocus(id), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    pub fn handle_key_down(&mut self, key: &Key, modifiers: Modifiers) -> Vec<Effect> {
        let Some(current) = self.focused.and_then(|id| self.cell(id)) else {
            return match key {
                Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::PageUp => self.set_focused(self.first_enabled().map(|c| c.id)),
                Key::End | Key::PageDown => self.set_focused(self.last_enabled().map(|c| c.id)),
                _ => Vec::new(),
            };
        };

        let next = match key {
            Key::ArrowRight => self.move_horizontal(current, 1),
            Key::ArrowLeft => self.move_horizontal(current, -1),
            Key::ArrowDown => self.move_vertical(current, 1),
            Key::ArrowUp => self.move_vertical(current, -1),
            Key::Home if modifiers.ctrl => self.first_enabled().map(|c| c.id),
            Key::End if modifiers.ctrl => self.last_enabled().map(|c| c.id),
            Key::Home => self.row_edge(current.row, true),
            Key::End => self.row_edge(current.row, false),
            Key::PageDown => self.move_vertical(current, self.page_size as isize),
            Key::PageUp => self.move_vertical(current, -(self.page_size as isize)),
            _ => return Vec::new(),
        };

        match next {
            Some(id) => self.set_focused(Some(id)),
            None => Vec::new(),
        }
    }

    fn cell(&self, id: NodeId) -> Option<GridCell> {
        self.cells.iter().copied().find(|c| c.id == id)
    }

    fn is_enabled(&self, id: NodeId) -> bool {
        self.cells.iter().any(|c| c.id == id && !c.disabled)
    }

    fn first_enabled(&self) -> Option<GridCell> {
        self.cells
            .iter()
            .copied()
            .filter(|c| !c.disabled)
            .min_by_key(|c| (c.row, c.col))
    }

    fn last_enabled(&self) -> Option<GridCell> {
        self.cells
            .iter()
            .copied()
            .filter(|c| !c.disabled)
            .max_by_key(|c| (c.row, c.col))
    }

    fn row_edge(&self, row: usize, first: bool) -> Option<NodeId> {
        let iter = self
            .cells
            .iter()
            .copied()
            .filter(|c| !c.disabled && c.row == row);
        let target = if first {
            iter.min_by_key(|c| c.col)
        } else {
            iter.max_by_key(|c| c.col)
        };
        target.map(|c| c.id)
    }

    fn move_horizontal(&self, current: GridCell, delta: isize) -> Option<NodeId> {
        let mut enabled: Vec<GridCell> =
            self.cells.iter().copied().filter(|c| !c.disabled).collect();
        enabled.sort_by_key(|c| (c.row, c.col));

        let idx = enabled.iter().position(|c| c.id == current.id)? as isize;
        let next_idx = idx + delta;
        if next_idx < 0 || next_idx >= enabled.len() as isize {
            return None;
        }
        Some(enabled[next_idx as usize].id)
    }

    fn move_vertical(&self, current: GridCell, delta_rows: isize) -> Option<NodeId> {
        let max_row = self.cells.iter().map(|c| c.row).max()?;
        let target_row = (current.row as isize + delta_rows).clamp(0, max_row as isize) as usize;

        // Thử hàng đích trước; nếu cả hàng đích bị disabled thì dò tiếp theo hướng di chuyển.
        let step: isize = if delta_rows >= 0 { 1 } else { -1 };
        let mut row = target_row as isize;
        while row >= 0 && row <= max_row as isize {
            if let Some(best) = self
                .cells
                .iter()
                .copied()
                .filter(|c| !c.disabled && c.row == row as usize)
                .min_by_key(|c| c.col.abs_diff(current.col))
                && best.id != current.id
            {
                return Some(best.id);
            }
            row += step;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_grid() -> GridFocus {
        // Lưới 3x3 (ô (1,1) bị disabled).
        let mut cells = Vec::new();
        let mut id = 1;
        for row in 0..3 {
            for col in 0..3 {
                cells.push(GridCell {
                    id: NodeId(id),
                    row,
                    col,
                    disabled: row == 1 && col == 1,
                });
                id += 1;
            }
        }
        GridFocus::new(cells, 2)
    }

    #[test]
    fn navigates_2d_rows_cols_edges_and_skips_disabled() {
        let mut grid = sample_grid();
        grid.set_focused(Some(NodeId(2))); // (0, 1)

        // ArrowDown từ (0,1): ô (1,1) disabled -> chọn ô gần nhất cùng hàng (1,0) = NodeId(4).
        grid.handle_key_down(&Key::ArrowDown, Modifiers::default());
        assert_eq!(grid.focused(), Some(NodeId(4)));

        // End nhảy về cuối hàng 1 -> (1,2) = NodeId(6).
        grid.handle_key_down(&Key::End, Modifiers::default());
        assert_eq!(grid.focused(), Some(NodeId(6)));

        // ArrowRight từ cuối hàng 1 -> sang đầu hàng 2 (2,0) = NodeId(7).
        grid.handle_key_down(&Key::ArrowRight, Modifiers::default());
        assert_eq!(grid.focused(), Some(NodeId(7)));

        // Ctrl+Home nhảy về đầu lưới (0,0) = NodeId(1).
        grid.handle_key_down(
            &Key::Home,
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
        );
        assert_eq!(grid.focused(), Some(NodeId(1)));
    }
}
