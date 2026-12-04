//! Behavior `PressBehavior`: Chuẩn hóa hành vi nhấn nút bằng chuột lẫn bàn phím (Enter / Space).
//! Xử lý các edge-case chuẩn native/WAI-ARIA:
//! - Nhấn chuột xuống nút A, kéo chuột ra ngoài rồi thả -> KHÔNG kích hoạt (hủy click).
//! - Giữ phím Enter/Space bị OS gửi `repeat: true` -> KHÔNG kích hoạt liên tục.
//!
//! Spec: W3C WCAG 2.2 SC 2.5.2 (Pointer Cancellation) + React Aria `usePress`

use crate::{Effect, Key, NodeId, PointerButton};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivationKey {
    Enter,
    Space,
}

impl ActivationKey {
    fn from_key(key: &Key) -> Option<Self> {
        match key {
            Key::Enter => Some(Self::Enter),
            Key::Space => Some(Self::Space),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct PressBehavior {
    pressed_by_pointer: Option<NodeId>,
    pressed_by_key: Option<(ActivationKey, NodeId)>,
}

impl PressBehavior {
    pub const fn new() -> Self {
        Self {
            pressed_by_pointer: None,
            pressed_by_key: None,
        }
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.pressed_by_pointer
            .or(self.pressed_by_key.map(|(_, target)| target))
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.pressed() == Some(id)
    }

    pub fn pointer_down_into(
        &mut self,
        button: PointerButton,
        target: Option<NodeId>,
        out: &mut Vec<Effect>,
    ) {
        if button != PointerButton::Primary {
            return;
        }
        if self.pressed_by_pointer != target {
            self.pressed_by_pointer = target;
            out.push(Effect::RequestRedraw);
        }
    }

    pub fn pointer_down(&mut self, button: PointerButton, target: Option<NodeId>) -> Vec<Effect> {
        let mut out = Vec::new();
        self.pointer_down_into(button, target, &mut out);
        out
    }

    pub fn pointer_up_into(
        &mut self,
        button: PointerButton,
        target: Option<NodeId>,
        out: &mut Vec<Effect>,
    ) {
        if button != PointerButton::Primary {
            return;
        }
        let Some(started) = self.pressed_by_pointer.take() else {
            return;
        };
        out.push(Effect::RequestRedraw);
        if target == Some(started) {
            out.push(Effect::Activated(started));
        }
    }

    pub fn pointer_up(&mut self, button: PointerButton, target: Option<NodeId>) -> Vec<Effect> {
        let mut out = Vec::new();
        self.pointer_up_into(button, target, &mut out);
        out
    }

    pub fn key_down_into(
        &mut self,
        key: &Key,
        repeat: bool,
        focused: Option<NodeId>,
        out: &mut Vec<Effect>,
    ) {
        if repeat {
            return;
        }
        let (Some(key), Some(target)) = (ActivationKey::from_key(key), focused) else {
            return;
        };
        self.pressed_by_key = Some((key, target));
        out.push(Effect::RequestRedraw);
    }

    pub fn key_down(&mut self, key: &Key, repeat: bool, focused: Option<NodeId>) -> Vec<Effect> {
        let mut out = Vec::new();
        self.key_down_into(key, repeat, focused, &mut out);
        out
    }

    pub fn key_up_into(&mut self, key: &Key, out: &mut Vec<Effect>) {
        let Some((pressed_key, started)) = self.pressed_by_key else {
            return;
        };
        if ActivationKey::from_key(key) != Some(pressed_key) {
            return;
        }
        self.pressed_by_key = None;
        out.push(Effect::RequestRedraw);
        out.push(Effect::Activated(started));
    }

    pub fn key_up(&mut self, key: &Key) -> Vec<Effect> {
        let mut out = Vec::new();
        self.key_up_into(key, &mut out);
        out
    }

    pub fn cancel_into(&mut self, out: &mut Vec<Effect>) {
        let pointer_was_pressed = self.pressed_by_pointer.take().is_some();
        let key_was_pressed = self.pressed_by_key.take().is_some();
        if pointer_was_pressed || key_was_pressed {
            out.push(Effect::RequestRedraw);
        }
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        let mut out = Vec::new();
        self.cancel_into(&mut out);
        out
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

        assert!(press.key_up(&Key::Enter).is_empty());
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
