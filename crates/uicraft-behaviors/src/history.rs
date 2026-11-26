//! Behavior `History<T>`: Ngăn xếp Undo / Redo thuần logic với khả năng gộp thay đổi liên tiếp
//! (coalescing theo `Timestamp`, ví dụ gõ nhiều ký tự nhanh hoặc kéo Slider liên tục thành 1 bước Undo).
//!
//! Spec: VS Code / Desktop Undo-Redo Coalescing Stack

use crate::Timestamp;

#[derive(Debug, Clone)]
pub struct History<T> {
    entries: Vec<T>,
    index: usize,
    max_entries: usize,
    coalesce_window_ms: u64,
    last_push_at: Option<Timestamp>,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(initial: T, max_entries: usize, coalesce_window_ms: u64) -> Self {
        Self {
            entries: vec![initial],
            index: 0,
            max_entries: max_entries.max(2),
            coalesce_window_ms,
            last_push_at: None,
        }
    }

    pub fn current(&self) -> &T {
        &self.entries[self.index]
    }

    pub fn can_undo(&self) -> bool {
        self.index > 0
    }

    pub fn can_redo(&self) -> bool {
        self.index + 1 < self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Ghi nhận trạng thái mới. Nếu giá trị không đổi -> bỏ qua.
    /// Nếu lần ghi trước nằm trong `coalesce_window_ms` (và không ở đầu ngăn xếp) -> ghi đè bước hiện tại.
    pub fn push(&mut self, value: T, now: Timestamp) {
        if self.entries[self.index] == value {
            return;
        }

        // Bỏ toàn bộ nhánh redo phía sau khi người dùng tạo thay đổi mới.
        self.entries.truncate(self.index + 1);

        let should_coalesce = self.coalesce_window_ms > 0
            && self.index > 0
            && self
                .last_push_at
                .is_some_and(|last| now.elapsed_since(last) <= self.coalesce_window_ms);

        if should_coalesce {
            self.entries[self.index] = value;
        } else {
            self.entries.push(value);
            self.index += 1;
            if self.entries.len() > self.max_entries {
                self.entries.remove(0);
                self.index -= 1;
            }
        }

        self.last_push_at = Some(now);
    }

    pub fn undo(&mut self) -> Option<&T> {
        if !self.can_undo() {
            return None;
        }
        self.index -= 1;
        self.last_push_at = None;
        Some(&self.entries[self.index])
    }

    pub fn redo(&mut self) -> Option<&T> {
        if !self.can_redo() {
            return None;
        }
        self.index += 1;
        self.last_push_at = None;
        Some(&self.entries[self.index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_coalescing_and_branch_truncation() {
        let mut h = History::new(0_i32, 4, 300);
        assert!(!h.can_undo());

        // Đẩy giá trị mới lúc t=100ms, rồi cập nhật nhanh lúc t=250ms (trong 300ms -> gộp!).
        h.push(10, Timestamp(100));
        h.push(20, Timestamp(250));
        assert_eq!(*h.current(), 20);
        assert_eq!(h.len(), 2); // [0, 20]

        // Đẩy bước mới sau 500ms -> tạo bước riêng [0, 20, 30].
        h.push(30, Timestamp(800));
        assert_eq!(h.len(), 3);

        assert_eq!(h.undo(), Some(&20));
        assert_eq!(h.undo(), Some(&0));
        assert_eq!(h.undo(), None);

        assert_eq!(h.redo(), Some(&20));

        // Push mới từ giữa lịch sử -> cắt nhánh redo (30).
        h.push(99, Timestamp(1500));
        assert!(!h.can_redo());
        assert_eq!(*h.current(), 99);
        assert_eq!(h.undo(), Some(&20));
    }

    #[test]
    fn enforces_max_entries_limit() {
        let mut h = History::new(0, 3, 0);
        h.push(1, Timestamp(10));
        h.push(2, Timestamp(20));
        h.push(3, Timestamp(30)); // Cắt bỏ 0 -> [1, 2, 3]
        assert_eq!(h.len(), 3);
        assert_eq!(h.undo(), Some(&2));
        assert_eq!(h.undo(), Some(&1));
        assert_eq!(h.undo(), None);
    }
}
