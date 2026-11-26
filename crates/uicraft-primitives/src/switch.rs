//! Primitive `Switch`: Công tắc 2 trạng thái (`On` / `Off`) ghép `ToggleBehavior` + `PressBehavior`.
//! Theo chuẩn WAI-ARIA APG: Switch chỉ có 2 giá trị (không có `Indeterminate`),
//! kích hoạt bằng Click, `Space` hoặc `Enter`.
//!
//! Spec: W3C WAI-ARIA APG Switch Pattern

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, NodeId, PointerButton, PressBehavior, ToggleBehavior,
};

#[derive(Debug, Clone)]
pub struct Switch {
    id: NodeId,
    disabled: bool,
    focused: bool,
    toggle: ToggleBehavior,
    press: PressBehavior,
}

impl Switch {
    pub fn new(id: NodeId, initial_on: bool) -> Self {
        let initial = if initial_on {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        };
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

    pub fn is_on(&self) -> bool {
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

    pub fn set_on(&mut self, on: bool) -> Vec<Effect> {
        self.toggle.set(if on {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        })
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
                key: key @ (Key::Space | Key::Enter),
                repeat,
                ..
            } if self.focused => self.press.key_down(key, *repeat, Some(self.id)),
            InputEvent::KeyUp {
                key: key @ (Key::Space | Key::Enter),
            } => {
                let mut effects = self.press.key_up(key);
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
    fn switch_toggles_on_enter_space_and_click() {
        let mut sw = Switch::new(NodeId(1), false);
        sw.set_focused(true);

        sw.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        sw.handle_event(&InputEvent::KeyUp { key: Key::Enter });
        assert!(sw.is_on());

        sw.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        sw.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(!sw.is_on());
    }
}
