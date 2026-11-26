//! Primitive `Checkbox`: Ghép `ToggleBehavior` + `PressBehavior`.
//! Theo chuẩn WAI-ARIA APG: Checkbox hỗ trợ 3 trạng thái (`Unchecked`, `Checked`, `Indeterminate`)
//! và kích hoạt bằng Click hoặc phím `Space` (không kích hoạt bằng `Enter` để tránh xung đột submit form).
//!
//! Spec: W3C WAI-ARIA APG Checkbox Pattern (Two-State & Tri-State)

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, NodeId, PointerButton, PressBehavior, ToggleBehavior,
};

#[derive(Debug, Clone)]
pub struct Checkbox {
    id: NodeId,
    disabled: bool,
    focused: bool,
    toggle: ToggleBehavior,
    press: PressBehavior,
}

impl Checkbox {
    pub fn new(id: NodeId, initial: CheckedState) -> Self {
        Self {
            id,
            disabled: false,
            focused: false,
            toggle: ToggleBehavior::new(id, initial),
            press: PressBehavior::new(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn state(&self) -> CheckedState {
        self.toggle.state()
    }

    pub fn is_checked(&self) -> bool {
        self.toggle.is_checked()
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_pressed(self.id)
    }

    pub fn set_state(&mut self, next: CheckedState) -> Vec<Effect> {
        self.toggle.set(next)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled && focused {
            return Vec::new();
        }
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            effects.push(Effect::RequestRedraw);
            effects
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.press.pointer_down(*button, Some(self.id)));
                    effects
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if effects.contains(&Effect::Activated(self.id)) {
                    effects.extend(self.toggle.toggle());
                }
                effects
            }
            InputEvent::KeyDown {
                key: Key::Space,
                repeat,
                ..
            } if self.focused => self.press.key_down(&Key::Space, *repeat, Some(self.id)),
            InputEvent::KeyUp { key: Key::Space } => {
                let mut effects = self.press.key_up(&Key::Space);
                if effects.contains(&Effect::Activated(self.id)) {
                    effects.extend(self.toggle.toggle());
                }
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn checkbox_toggles_on_space_and_click_but_ignores_enter() {
        let mut cb = Checkbox::new(NodeId(1), CheckedState::Indeterminate);
        cb.set_focused(true);

        // Enter không đảo checkbox.
        cb.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        cb.handle_event(&InputEvent::KeyUp { key: Key::Enter });
        assert_eq!(cb.state(), CheckedState::Indeterminate);

        // Space -> Indeterminate chuyển sang Checked.
        cb.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        let effects = cb.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert_eq!(cb.state(), CheckedState::Checked);
        assert!(effects.contains(&Effect::CheckedChanged {
            target: NodeId(1),
            state: CheckedState::Checked
        }));
    }

    #[test]
    fn disabled_checkbox_ignores_all_events() {
        let mut cb = Checkbox::new(NodeId(1), CheckedState::Unchecked).with_disabled(true);
        cb.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        cb.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(!cb.is_checked());
        assert!(!cb.is_focused());
    }
}
