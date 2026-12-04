//! Behavior `SelectionModel`: Quản lý trạng thái chọn 1 mục, chọn nhiều mục, hoặc chọn theo dải (range).
//! Dùng chung cho Tabs, RadioGroup, SegmentedControl, Listbox, Select, Table, Tree...
//!
//! Spec: W3C WAI-ARIA APG Listbox / Grid Selection (Single, Multi, Shift-Range)

use crate::{Effect, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionMode {
    Single,
    Multiple,
}

#[derive(Debug, Clone)]
pub struct SelectionModel {
    mode: SelectionMode,
    /// Cho phép bỏ chọn hết (rỗng) hay luôn phải giữ ít nhất 1 mục được chọn (ví dụ Tabs/Radio).
    allow_empty: bool,
    selected: Vec<NodeId>,
    anchor: Option<NodeId>,
}

impl SelectionModel {
    pub fn new(mode: SelectionMode, allow_empty: bool) -> Self {
        Self {
            mode,
            allow_empty,
            selected: Vec::new(),
            anchor: None,
        }
    }

    pub fn with_initial(mut self, initial: impl IntoIterator<Item = NodeId>) -> Self {
        for id in initial {
            if !self.selected.contains(&id) {
                self.selected.push(id);
                if self.mode == SelectionMode::Single {
                    break;
                }
            }
        }
        self.anchor = self.selected.first().copied();
        self
    }

    pub fn selected(&self) -> &[NodeId] {
        &self.selected
    }

    pub fn first_selected(&self) -> Option<NodeId> {
        self.selected.first().copied()
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selected.contains(&id)
    }

    /// Chọn duy nhất mục `id` (thay thế lựa chọn cũ).
    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        self.anchor = Some(id);
        if self.selected.len() == 1 && self.selected[0] == id {
            return Vec::new();
        }
        self.selected.clear();
        self.selected.push(id);
        self.emit_changed()
    }

    /// Explicitly reset selection when the owner leaves the selectable view.
    pub fn clear(&mut self) -> Vec<Effect> {
        self.anchor = None;
        if self.selected.is_empty() {
            return Vec::new();
        }
        self.selected.clear();
        self.emit_changed()
    }

    /// Đảo trạng thái chọn của mục `id` (tôn trọng `mode` và `allow_empty`).
    pub fn toggle(&mut self, id: NodeId) -> Vec<Effect> {
        if let Some(pos) = self.selected.iter().position(|&item| item == id) {
            if !self.allow_empty && self.selected.len() == 1 {
                return Vec::new();
            }
            self.selected.remove(pos);
            self.anchor = Some(id);
            return self.emit_changed();
        }

        match self.mode {
            SelectionMode::Single => self.select(id),
            SelectionMode::Multiple => {
                self.selected.push(id);
                self.anchor = Some(id);
                self.emit_changed()
            }
        }
    }

    /// Đặt lại lựa chọn của mô hình hoặc cập nhật cờ `allow_empty`.
    pub fn set_allow_empty(&mut self, allow_empty: bool) {
        self.allow_empty = allow_empty;
    }

    /// Chọn tất cả mục trong `ordered_items` (chỉ có tác dụng ở `SelectionMode::Multiple`).
    pub fn select_all(&mut self, ordered_items: &[NodeId]) -> Vec<Effect> {
        if self.mode != SelectionMode::Multiple {
            return Vec::new();
        }
        let mut next = Vec::with_capacity(ordered_items.len());
        for &id in ordered_items {
            if !next.contains(&id) {
                next.push(id);
            }
        }
        let already_all =
            self.selected.len() == next.len() && next.iter().all(|id| self.selected.contains(id));
        if already_all {
            return Vec::new();
        }
        self.selected = next;
        self.anchor = self
            .anchor
            .filter(|id| self.selected.contains(id))
            .or_else(|| self.selected.first().copied());
        self.emit_changed()
    }

    /// Chọn cả một dải từ `anchor` tới `target` (dùng cho Shift+Click / Shift+Arrow).
    pub fn select_range(&mut self, ordered_items: &[NodeId], target: NodeId) -> Vec<Effect> {
        if self.mode == SelectionMode::Single {
            return self.select(target);
        }

        let Some(anchor) = self.anchor else {
            return self.select(target);
        };

        let Some(start) = ordered_items.iter().position(|&id| id == anchor) else {
            return self.select(target);
        };
        let Some(end) = ordered_items.iter().position(|&id| id == target) else {
            return Vec::new();
        };

        let (lo, hi) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let next: Vec<NodeId> = ordered_items[lo..=hi].to_vec();

        if self.selected == next {
            return Vec::new();
        }
        self.selected = next;
        self.emit_changed()
    }

    fn emit_changed(&self) -> Vec<Effect> {
        vec![
            Effect::SelectionChanged(self.selected.clone()),
            Effect::RequestRedraw,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_selection_respects_allow_empty_false() {
        let mut sel = SelectionModel::new(SelectionMode::Single, false).with_initial([NodeId(1)]);
        assert!(sel.is_selected(NodeId(1)));

        // Không được phép rỗng -> toggle mục duy nhất sẽ không làm gì.
        assert!(sel.toggle(NodeId(1)).is_empty());
        assert_eq!(sel.selected(), &[NodeId(1)]);

        // Chọn mục khác -> thay thế.
        let effects = sel.select(NodeId(2));
        assert_eq!(
            effects,
            vec![
                Effect::SelectionChanged(vec![NodeId(2)]),
                Effect::RequestRedraw
            ]
        );
        assert!(!sel.is_selected(NodeId(1)));
        assert!(sel.is_selected(NodeId(2)));
    }

    #[test]
    fn multiple_selection_toggle_and_range() {
        let items = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
        let mut sel = SelectionModel::new(SelectionMode::Multiple, true);

        sel.toggle(NodeId(2));
        sel.select_range(&items, NodeId(4));
        assert_eq!(sel.selected(), &[NodeId(2), NodeId(3), NodeId(4)]);

        sel.toggle(NodeId(3));
        assert_eq!(sel.selected(), &[NodeId(2), NodeId(4)]);
    }

    #[test]
    fn reverse_range_selection_and_allow_empty_true() {
        let items = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
        let mut multi = SelectionModel::new(SelectionMode::Multiple, true);
        multi.toggle(NodeId(4));
        multi.select_range(&items, NodeId(2));
        assert_eq!(multi.selected(), &[NodeId(2), NodeId(3), NodeId(4)]);

        let mut single_empty =
            SelectionModel::new(SelectionMode::Single, true).with_initial([NodeId(1)]);
        let effects = single_empty.toggle(NodeId(1));
        assert_eq!(
            effects,
            vec![Effect::SelectionChanged(vec![]), Effect::RequestRedraw]
        );
        assert!(single_empty.selected().is_empty());
    }

    #[test]
    fn select_all_only_affects_multiple_mode_and_is_idempotent() {
        let items = [NodeId(1), NodeId(2), NodeId(3)];
        let mut single =
            SelectionModel::new(SelectionMode::Single, false).with_initial([NodeId(1)]);
        assert!(single.select_all(&items).is_empty());
        assert_eq!(single.selected(), &[NodeId(1)]);

        let mut multi =
            SelectionModel::new(SelectionMode::Multiple, true).with_initial([NodeId(3)]);
        let effects = multi.select_all(&items);
        assert_eq!(
            effects,
            vec![
                Effect::SelectionChanged(vec![NodeId(1), NodeId(2), NodeId(3)]),
                Effect::RequestRedraw,
            ]
        );
        assert_eq!(multi.selected(), &[NodeId(1), NodeId(2), NodeId(3)]);
        // Calling select_all again when all items are selected emits no effects.
        assert!(multi.select_all(&items).is_empty());
    }
}
