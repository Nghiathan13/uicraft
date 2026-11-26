//! Behavior `Dismiss`: Quản lý chồng các lớp nổi (`LayerStack`) và khôi phục focus (`FocusRecovery`).
//! Đảm bảo:
//! - Nhấn `Esc` chỉ đóng lớp nổi TRÊN CÙNG (topmost).
//! - Đóng lớp nổi bằng `Esc` hoặc chọn xong mục sẽ tự trả focus về nút đã mở nó.
//!
//! Spec: Radix / Reka UI DismissableLayer (`LayerStack` LIFO + `FocusRecovery`)

use crate::{Effect, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismissReason {
    Escape,
    OutsidePointer,
    WindowBlur,
    ItemSelect,
}

/// Ngăn xếp theo dõi thứ tự Z-order của các lớp nổi đang mở (Dialog, Menu, Submenu, Popover...).
#[derive(Debug, Default, Clone)]
pub struct LayerStack {
    layers: Vec<NodeId>,
}

impl LayerStack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, layer: NodeId) {
        self.remove(layer);
        self.layers.push(layer);
    }

    pub fn remove(&mut self, layer: NodeId) {
        if let Some(pos) = self.layers.iter().position(|&id| id == layer) {
            self.layers.remove(pos);
        }
    }

    pub fn top(&self) -> Option<NodeId> {
        self.layers.last().copied()
    }

    pub fn is_top(&self, layer: NodeId) -> bool {
        self.top() == Some(layer)
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
}

/// Ghi nhớ phần tử cần trả focus về sau khi lớp nổi đóng lại (ví dụ nút mở Dropdown/Dialog).
#[derive(Debug, Default, Clone)]
pub struct FocusRecovery {
    return_to: Option<NodeId>,
}

impl FocusRecovery {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lưu lại phần tử đích (thường là trigger) ngay trước khi mở lớp nổi.
    pub fn capture(&mut self, target: Option<NodeId>) {
        self.return_to = target;
    }

    /// Khôi phục focus về phần tử đã lưu (nếu lý do đóng nên trả focus, vd Esc hoặc chọn mục).
    pub fn restore(&mut self) -> Vec<Effect> {
        match self.return_to.take() {
            Some(id) => vec![Effect::SetFocus(id), Effect::RequestRedraw],
            None => Vec::new(),
        }
    }

    /// Bỏ qua khôi phục (ví dụ người dùng click thẳng sang một ô input khác bên ngoài).
    pub fn clear(&mut self) {
        self.return_to = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_stack_tracks_topmost_layer() {
        let mut stack = LayerStack::new();
        stack.push(NodeId(1)); // Menu cha
        stack.push(NodeId(2)); // Submenu con
        assert!(!stack.is_top(NodeId(1)));
        assert!(stack.is_top(NodeId(2)));

        stack.remove(NodeId(2));
        assert!(stack.is_top(NodeId(1)));
    }

    #[test]
    fn focus_recovery_restores_once() {
        let mut recovery = FocusRecovery::new();
        recovery.capture(Some(NodeId(5)));

        assert_eq!(
            recovery.restore(),
            vec![Effect::SetFocus(NodeId(5)), Effect::RequestRedraw]
        );
        // Lần gọi thứ 2 không phát lặp.
        assert!(recovery.restore().is_empty());
    }
}
