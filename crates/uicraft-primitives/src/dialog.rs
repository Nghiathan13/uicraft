//! Primitive `Dialog`: Ghép 4 behaviors từ Tầng 2:
//! `Disclosure` + `FocusTrap` + `FocusRecovery` + `PressBehavior`.
//! Khóa `Tab` / `Shift+Tab` bên trong hộp thoại, đóng bằng `Esc` hoặc click lớp nền tối (backdrop)
//! và tự động khôi phục focus về nút đã mở Dialog!
//!
//! Spec: W3C WAI-ARIA APG Dialog (Modal) Pattern + Radix Dialog

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
    PointerButton, PressBehavior, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct Dialog {
    dialog_id: NodeId,
    backdrop_id: NodeId,
    cancel_id: NodeId,
    confirm_id: NodeId,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    press: PressBehavior,
}

impl Dialog {
    pub fn new(
        dialog_id: NodeId,
        backdrop_id: NodeId,
        cancel_id: NodeId,
        confirm_id: NodeId,
    ) -> Self {
        Self {
            dialog_id,
            backdrop_id,
            cancel_id,
            confirm_id,
            disclosure: Disclosure::new(dialog_id, false),
            trap: FocusTrap::new(vec![
                FocusItem::enabled(cancel_id),
                FocusItem::enabled(confirm_id),
            ]),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
        }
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

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
    }

    /// Mở hộp thoại, ghi nhớ phần tử cần trả focus về (`return_focus_to`), và bật `FocusTrap`.
    pub fn open(&mut self, return_focus_to: Option<NodeId>) -> Vec<Effect> {
        if self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(return_focus_to);
        let mut effects = self.disclosure.open();
        effects.extend(self.trap.activate());
        effects
    }

    /// Đóng hộp thoại, tắt `FocusTrap` và trả focus về đúng nút đã mở nó.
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
                let mut effects = self.trap.set_focused(*target);
                if !effects.is_empty() {
                    self.press.cancel_into(&mut effects);
                }
                let valid = target.filter(|id| *id == self.backdrop_id || self.trap.contains(*id));
                self.press.pointer_down_into(*button, valid, &mut effects);
                effects
            }

            InputEvent::PointerUp { button, target, .. } if *button == PointerButton::Primary => {
                let mut effects = self.press.pointer_up(*button, *target);
                let backdrop_activation = Effect::Activated(self.backdrop_id);
                if effects.contains(&backdrop_activation) {
                    effects.retain(|effect| *effect != backdrop_activation);
                    effects.extend(self.close());
                } else {
                    self.close_if_action_activated(&mut effects);
                }
                effects
            }

            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => match key {
                Key::Escape => self.close(),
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

            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Click
                    if *target == self.cancel_id || *target == self.confirm_id =>
                {
                    let mut effects = vec![Effect::Activated(*target)];
                    self.close_if_action_activated(&mut effects);
                    effects
                }
                SemanticAction::Focus if self.trap.contains(*target) => {
                    let mut effects = self.trap.set_focused(Some(*target));
                    if !effects.is_empty() {
                        self.press.cancel_into(&mut effects);
                    }
                    effects
                }
                _ => Vec::new(),
            },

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
    fn dialog_traps_focus_and_restores_trigger_on_escape() {
        let mut dialog = Dialog::new(NodeId(100), NodeId(101), NodeId(102), NodeId(103));

        // Mở từ Trigger NodeId(2) -> focus tự vào Cancel (102).
        dialog.open(Some(NodeId(2)));
        assert!(dialog.is_open());
        assert!(dialog.is_focused(NodeId(102)));

        // Tab -> Confirm (103).
        dialog.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(dialog.is_focused(NodeId(103)));

        // Tab nữa -> quay vòng về Cancel (102), không thoát ra ngoài!
        dialog.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(dialog.is_focused(NodeId(102)));

        // Shift+Tab -> quay ngược lại Confirm (103).
        dialog.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
        });
        assert!(dialog.is_focused(NodeId(103)));

        // Esc -> đóng dialog và trả focus về Trigger NodeId(2).
        let effects = dialog.handle_event(&InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!dialog.is_open());
        assert!(effects.contains(&Effect::SetFocus(NodeId(2))));
    }

    #[test]
    fn backdrop_click_and_confirm_button_close_and_restore_focus() {
        let mut dialog = Dialog::new(NodeId(100), NodeId(101), NodeId(102), NodeId(103));
        dialog.open(Some(NodeId(9)));

        // Click nền tối (Backdrop 101) -> đóng sau khi thả chuột & trả focus về NodeId(9).
        dialog.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(101)),
        });
        assert!(dialog.is_open());
        let effects = dialog.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(101)),
        });
        assert!(!dialog.is_open());
        assert!(!effects.contains(&Effect::Activated(NodeId(101))));
        assert!(effects.contains(&Effect::SetFocus(NodeId(9))));

        // Mở lại rồi click Confirm (103) -> phát Activated(103), đóng & trả focus về NodeId(9).
        dialog.open(Some(NodeId(9)));
        dialog.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(103)),
        });
        let up = dialog.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(103)),
        });
        assert!(up.contains(&Effect::Activated(NodeId(103))));
        assert!(up.contains(&Effect::SetFocus(NodeId(9))));
        assert!(!dialog.is_open());
    }

    #[test]
    fn backdrop_dismissal_cancels_when_released_inside_or_when_window_loses_focus() {
        let mut dialog = Dialog::new(NodeId(100), NodeId(101), NodeId(102), NodeId(103));
        dialog.open(Some(NodeId(9)));
        let down = InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(101)),
        };
        dialog.handle_event(&down);
        dialog.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(103)),
        });
        assert!(dialog.is_open());
        assert!(dialog.is_focused(NodeId(102)));

        dialog.handle_event(&down);
        dialog.handle_event(&InputEvent::WindowFocused(false));
        dialog.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(101)),
        });
        assert!(dialog.is_open());
    }
}
