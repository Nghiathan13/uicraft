//! Behavior `PressBehavior`: Chuẩn hóa hành vi nhấn nút bằng chuột lẫn bàn phím (Enter / Space).
//! Xử lý các edge-case chuẩn native/WAI-ARIA:
//! - Nhấn chuột xuống nút A, kéo chuột ra ngoài rồi thả -> KHÔNG kích hoạt (hủy click).
//! - Giữ phím Enter/Space bị OS gửi `repeat: true` -> KHÔNG kích hoạt liên tục.
//!
//! Spec: W3C WCAG 2.2 SC 2.5.2 (Pointer Cancellation) + React Aria `usePress`

use crate::{Effect, Key, NodeId, PointerButton};

#[derive(Debug, Default, Clone)]
pub struct PressBehavior {
    pressed_by_pointer: Option<NodeId>,
    pressed_by_key: Option<NodeId>,
}

impl PressBehavior {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.pressed_by_pointer.or(self.pressed_by_key)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.pressed() == Some(id)
    }

    pub fn pointer_down(&mut self, button: PointerButton, target: Option<NodeId>) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }
        if self.pressed_by_pointer != target {
            self.pressed_by_pointer = target;
            return vec![Effect::RequestRedraw];
        }
        Vec::new()
    }

    pub fn pointer_up(&mut self, button: PointerButton, target: Option<NodeId>) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }

        let Some(started) = self.pressed_by_pointer.take() else {
            return Vec::new();
        };

        let mut effects = vec![Effect::RequestRedraw];
        // Chỉ kích hoạt khi thả chuột đúng trên cùng node đã bấm xuống.
        if target == Some(started) {
            effects.push(Effect::Activated(started));
        }
        effects
    }

    pub fn key_down(&mut self, key: &Key, repeat: bool, focused: Option<NodeId>) -> Vec<Effect> {
        if repeat {
            return Vec::new();
        }
        let Some(target) = focused else {
            return Vec::new();
        };

        match key {
            Key::Space | Key::Enter => {
                self.pressed_by_key = Some(target);
                vec![Effect::RequestRedraw]
            }
            _ => Vec::new(),
        }
    }

    pub fn key_up(&mut self, key: &Key) -> Vec<Effect> {
        if !matches!(key, Key::Space | Key::Enter) {
            return Vec::new();
        }

        let Some(started) = self.pressed_by_key.take() else {
            return Vec::new();
        };

        vec![Effect::RequestRedraw, Effect::Activated(started)]
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        if self.pressed_by_pointer.take().is_some() || self.pressed_by_key.take().is_some() {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_click_activates_only_when_released_on_same_target() {
        let mut press = PressBehavior::new();
        press.pointer_down(PointerButton::Primary, Some(NodeId(1)));
        assert!(press.is_pressed(NodeId(1)));

        // Thả chuột ra ngoài -> hủy, không phát Activated.
        let effects = press.pointer_up(PointerButton::Primary, None);
        assert!(!effects.contains(&Effect::Activated(NodeId(1))));
        assert!(!press.is_pressed(NodeId(1)));

        // Nhấn và thả đúng NodeId(1) -> phát Activated.
        press.pointer_down(PointerButton::Primary, Some(NodeId(1)));
        let effects = press.pointer_up(PointerButton::Primary, Some(NodeId(1)));
        assert!(effects.contains(&Effect::Activated(NodeId(1))));
    }

    #[test]
    fn keyboard_press_ignores_repeat_and_activates_on_key_up() {
        let mut press = PressBehavior::new();
        assert!(
            !press
                .key_down(&Key::Space, false, Some(NodeId(2)))
                .is_empty()
        );
        assert!(
            press
                .key_down(&Key::Space, true, Some(NodeId(2)))
                .is_empty()
        );
        assert!(press.is_pressed(NodeId(2)));

        let effects = press.key_up(&Key::Space);
        assert!(effects.contains(&Effect::Activated(NodeId(2))));
        assert!(!press.is_pressed(NodeId(2)));
    }

    #[test]
    fn ignores_secondary_button_and_cancels_on_blur() {
        let mut press = PressBehavior::new();
        assert!(
            press
                .pointer_down(PointerButton::Secondary, Some(NodeId(1)))
                .is_empty()
        );
        assert!(
            press
                .pointer_up(PointerButton::Secondary, Some(NodeId(1)))
                .is_empty()
        );

        // Đang giữ chuột thì cancel (ví dụ mất focus cửa sổ) -> không kích hoạt khi thả chuột sau đó.
        press.pointer_down(PointerButton::Primary, Some(NodeId(1)));
        assert_eq!(press.cancel(), vec![Effect::RequestRedraw]);
        assert!(!press.is_pressed(NodeId(1)));
        assert!(
            press
                .pointer_up(PointerButton::Primary, Some(NodeId(1)))
                .is_empty()
        );

        // Nhấn phím khi không có node nào focus -> bỏ qua.
        assert!(press.key_down(&Key::Enter, false, None).is_empty());
    }
}
