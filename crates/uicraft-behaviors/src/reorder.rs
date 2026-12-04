//! Behavior `ReorderBehavior`: Kéo thả đổi thứ tự danh sách bằng cả **Chuột** (Pointer Capture)
//! lẫn **Bàn phím** (nhấn `Space` để nhấc mục lên → `↑/↓` đổi vị trí → `Space`/`Enter` thả xuống,
//! `Esc` để hủy và khôi phục lại đúng thứ tự ban đầu!).
//!
//! Spec: dnd-kit / React Aria Sortable List Reordering (pointer + keyboard)

use crate::{Effect, Key, NodeId};

#[derive(Debug, Clone)]
struct ReorderSession {
    item: NodeId,
    original_order: Vec<NodeId>,
    by_keyboard: bool,
}

#[derive(Debug, Clone)]
pub struct ReorderBehavior {
    order: Vec<NodeId>,
    session: Option<ReorderSession>,
}

impl ReorderBehavior {
    pub fn new(order: Vec<NodeId>) -> Self {
        Self {
            order,
            session: None,
        }
    }

    pub fn order(&self) -> &[NodeId] {
        &self.order
    }

    pub fn active_item(&self) -> Option<NodeId> {
        self.session.as_ref().map(|s| s.item)
    }

    pub fn is_reordering(&self) -> bool {
        self.session.is_some()
    }

    pub fn is_pointer_reordering(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| !session.by_keyboard)
    }

    /// Index of the active item before the current reorder session began.
    pub fn original_index(&self) -> Option<usize> {
        let session = self.session.as_ref()?;
        session
            .original_order
            .iter()
            .position(|&id| id == session.item)
    }

    /// Bắt đầu kéo sắp xếp bằng chuột (phát `CapturePointer`).
    pub fn start_pointer(&mut self, item: NodeId) -> Vec<Effect> {
        if !self.order.contains(&item) {
            return Vec::new();
        }
        self.session = Some(ReorderSession {
            item,
            original_order: self.order.clone(),
            by_keyboard: false,
        });
        vec![Effect::CapturePointer(item), Effect::RequestRedraw]
    }

    /// Bắt đầu nhấc mục lên bằng bàn phím (`Space`).
    pub fn start_keyboard(&mut self, item: NodeId) -> Vec<Effect> {
        if !self.order.contains(&item) {
            return Vec::new();
        }
        self.session = Some(ReorderSession {
            item,
            original_order: self.order.clone(),
            by_keyboard: true,
        });
        vec![Effect::RequestRedraw]
    }

    /// Di chuyển mục đang kéo tới vị trí `target_index`.
    pub fn move_to_index(&mut self, target_index: usize) -> Vec<Effect> {
        let Some(item) = self.active_item() else {
            return Vec::new();
        };
        self.reorder_item(item, target_index)
    }

    /// Commit a direct move, for example from a Move Up or Move Down button.
    pub fn move_item_to(&mut self, item: NodeId, target_index: usize) -> Vec<Effect> {
        if self.is_reordering() {
            return Vec::new();
        }
        self.reorder_item(item, target_index)
    }

    fn reorder_item(&mut self, item: NodeId, target_index: usize) -> Vec<Effect> {
        let Some(from) = self.order.iter().position(|&id| id == item) else {
            return Vec::new();
        };
        let to = target_index.min(self.order.len().saturating_sub(1));
        if from == to {
            return Vec::new();
        }

        let moved = self.order.remove(from);
        self.order.insert(to, moved);
        vec![Effect::Reordered { item, from, to }, Effect::RequestRedraw]
    }

    /// Xử lý phím khi đang nhấc mục bằng bàn phím (`↑`/`↓` dịch chuyển, `Space`/`Enter` chốt, `Esc` hủy).
    pub fn handle_key_down(&mut self, key: &Key) -> Vec<Effect> {
        let Some(session) = self.session.as_ref() else {
            return Vec::new();
        };
        if !session.by_keyboard {
            return if *key == Key::Escape {
                self.cancel()
            } else {
                Vec::new()
            };
        }

        let item = session.item;
        let Some(idx) = self.order.iter().position(|&id| id == item) else {
            return Vec::new();
        };

        match key {
            Key::ArrowUp | Key::ArrowLeft => self.move_to_index(idx.saturating_sub(1)),
            Key::ArrowDown | Key::ArrowRight => self.move_to_index(idx + 1),
            Key::Home => self.move_to_index(0),
            Key::End => self.move_to_index(self.order.len().saturating_sub(1)),
            Key::Space | Key::Enter => self.commit(),
            Key::Escape => self.cancel(),
            _ => Vec::new(),
        }
    }

    pub fn commit(&mut self) -> Vec<Effect> {
        let Some(session) = self.session.take() else {
            return Vec::new();
        };
        let mut effects = vec![Effect::RequestRedraw];
        if !session.by_keyboard {
            effects.push(Effect::ReleasePointer(session.item));
        }
        effects
    }

    /// Hủy thao tác kéo và khôi phục lại đúng thứ tự trước khi nhấc lên!
    pub fn cancel(&mut self) -> Vec<Effect> {
        let Some(session) = self.session.take() else {
            return Vec::new();
        };
        self.order = session.original_order;
        let mut effects = vec![Effect::RequestRedraw];
        if !session.by_keyboard {
            effects.push(Effect::ReleasePointer(session.item));
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_reorder_moves_commits_and_escape_restores_original() {
        let mut r = ReorderBehavior::new(vec![NodeId(1), NodeId(2), NodeId(3)]);

        // Nhấc NodeId(1), đẩy xuống vị trí cuối rồi chốt bằng Space.
        r.start_keyboard(NodeId(1));
        let e1 = r.handle_key_down(&Key::ArrowDown);
        assert!(e1.contains(&Effect::Reordered {
            item: NodeId(1),
            from: 0,
            to: 1
        }));
        r.handle_key_down(&Key::ArrowDown);
        r.handle_key_down(&Key::Space);
        assert!(!r.is_reordering());
        assert_eq!(r.order(), &[NodeId(2), NodeId(3), NodeId(1)]);

        // Nhấc NodeId(1) lên, dịch về đầu nhưng nhấn Esc -> khôi phục lại [2, 3, 1]!
        r.start_keyboard(NodeId(1));
        r.handle_key_down(&Key::Home);
        assert_eq!(r.order(), &[NodeId(1), NodeId(2), NodeId(3)]);
        r.handle_key_down(&Key::Escape);
        assert_eq!(r.order(), &[NodeId(2), NodeId(3), NodeId(1)]);
    }

    #[test]
    fn direct_move_commits_only_when_there_is_no_active_reorder() {
        let [a, b, c] = [NodeId(1), NodeId(2), NodeId(3)];
        let mut reorder = ReorderBehavior::new(vec![a, b, c]);
        assert_eq!(
            reorder.move_item_to(c, 0),
            [
                Effect::Reordered {
                    item: c,
                    from: 2,
                    to: 0
                },
                Effect::RequestRedraw
            ],
        );
        assert_eq!(reorder.order(), &[c, a, b]);

        reorder.start_pointer(a);
        assert!(reorder.is_pointer_reordering());
        assert_eq!(reorder.original_index(), Some(1));
        reorder.move_to_index(0);
        assert_eq!(reorder.original_index(), Some(1));
        assert!(reorder.move_item_to(b, 0).is_empty());
        reorder.cancel();
        assert_eq!(reorder.order(), &[c, a, b]);
        assert!(!reorder.is_pointer_reordering());
        assert_eq!(reorder.original_index(), None);
    }
}
