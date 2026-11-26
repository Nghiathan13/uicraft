//! Primitive `AlertDialog`: Hộp thoại cảnh báo bắt buộc phản hồi rõ ràng (vd xóa dữ liệu).
//! Khác với `Dialog` thường:
//! - **KHÔNG đóng** khi click vào lớp nền tối (backdrop).
//! - Mặc định **KHÔNG đóng** bằng `Escape` (có thể bật tùy chọn nếu cần), bắt buộc người dùng
//!   chọn rõ nút `Cancel` hoặc `Confirm`.
//!
//! Spec: W3C WAI-ARIA APG Alert and Message Dialogs Pattern

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
    PointerButton, PressBehavior,
};

#[derive(Debug, Clone)]
pub struct AlertDialog {
    dialog_id: NodeId,
    cancel_id: NodeId,
    confirm_id: NodeId,
    allow_escape: bool,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    press: PressBehavior,
}

impl AlertDialog {
    pub fn new(dialog_id: NodeId, cancel_id: NodeId, confirm_id: NodeId) -> Self {
        Self {
            dialog_id,
            cancel_id,
            confirm_id,
            allow_escape: false,
            disclosure: Disclosure::new(dialog_id, false),
            trap: FocusTrap::new(vec![
                FocusItem::enabled(cancel_id),
                FocusItem::enabled(confirm_id),
            ]),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
        }
    }

    pub fn with_allow_escape(mut self, allow: bool) -> Self {
        self.allow_escape = allow;
        self
    }

    pub fn id(&self) -> NodeId {
        self.dialog_id
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.is_open() && self.trap.focused() == Some(id)
    }

    pub fn open(&mut self, return_focus_to: Option<NodeId>) -> Vec<Effect> {
        if self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(return_focus_to);
        let mut effects = self.disclosure.open();
        effects.extend(self.trap.activate());
        effects
    }

    pub fn close(&mut self) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        effects.extend(self.trap.deactivate());
        effects.extend(self.disclosure.close());
        effects.extend(self.recovery.restore());
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                // Cố tình KHÔNG đóng khi bấm vào backdrop hay vùng ngoài.
                if let Some(id) = *target
                    && self.trap.contains(id)
                {
                    let mut effects = self.trap.set_focused(Some(id));
                    effects.extend(self.press.pointer_down(*button, Some(id)));
                    effects
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, target, .. } if *button == PointerButton::Primary => {
                let valid = target.filter(|id| self.trap.contains(*id));
                let mut effects = self.press.pointer_up(*button, valid);
                self.close_if_action_activated(&mut effects);
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => match key {
                Key::Escape if self.allow_escape => self.close(),
                Key::Tab => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.trap.handle_tab(modifiers.shift));
                    effects
                }
                Key::Enter | Key::Space => self.press.key_down(key, *repeat, self.trap.focused()),
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                self.close_if_action_activated(&mut effects);
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    fn close_if_action_activated(&mut self, effects: &mut Vec<Effect>) {
        let should_close = effects.iter().any(|e| {
            matches!(e, Effect::Activated(id) if *id == self.cancel_id || *id == self.confirm_id)
        });
        if should_close {
            effects.extend(self.close());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn alert_dialog_ignores_backdrop_and_escape_by_default() {
        let mut alert = AlertDialog::new(NodeId(10), NodeId(11), NodeId(12));
        alert.open(Some(NodeId(1)));
        assert!(alert.is_open());

        // Click ngoài / backdrop -> KHÔNG đóng!
        alert.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(alert.is_open());

        // Nhấn Esc mặc định -> KHÔNG đóng!
        alert.handle_event(&InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(alert.is_open());

        // Bấm Cancel (11) -> đóng & trả focus về NodeId(1).
        alert.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        let up = alert.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(!alert.is_open());
        assert!(up.contains(&Effect::SetFocus(NodeId(1))));
    }
}
