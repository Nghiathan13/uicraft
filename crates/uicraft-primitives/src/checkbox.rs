//! Primitive `Checkbox`: Ghép `ToggleBehavior` + `PressBehavior`.
//! Theo chuẩn WAI-ARIA APG: Checkbox hỗ trợ 3 trạng thái (`Unchecked`, `Checked`, `Indeterminate`)
//! và kích hoạt bằng Click hoặc phím `Space` (không kích hoạt bằng `Enter` để tránh xung đột submit form).
//!
//! Spec: W3C WAI-ARIA APG Checkbox Pattern (Two-State & Tri-State)

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, NodeId, PointerButton, PressBehavior, SemanticAction,
    ToggleBehavior,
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
        if disabled {
            self.set_focused(false);
            self.press.cancel();
        }
        self.disabled = disabled;
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = self.set_focused(false);
            eff.extend(self.press.cancel());
            eff
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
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
                modifiers,
            } if self.focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                self.press.key_down(&Key::Space, *repeat, Some(self.id))
            }
            InputEvent::KeyUp { key: Key::Space } => {
                let mut effects = self.press.key_up(&Key::Space);
                if effects.contains(&Effect::Activated(self.id)) {
                    effects.extend(self.toggle.toggle());
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Click => {
                    let mut effects = vec![Effect::Activated(self.id)];
                    effects.extend(self.toggle.toggle());
                    effects
                }
                _ => Vec::new(),
            },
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

        // Space -> Checked chuyển sang Unchecked.
        cb.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        let effects = cb.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert_eq!(cb.state(), CheckedState::Unchecked);
        assert!(effects.contains(&Effect::CheckedChanged {
            target: NodeId(1),
            state: CheckedState::Unchecked
        }));

        // Space kèm Ctrl/Alt/Meta bị bỏ qua.
        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            cb.handle_event(&InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers,
            });
            cb.handle_event(&InputEvent::KeyUp { key: Key::Space });
            assert_eq!(cb.state(), CheckedState::Unchecked);
            assert!(!cb.is_pressed());
        }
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

    #[test]
    fn assistive_technology_can_focus_and_toggle_an_enabled_checkbox() {
        let id = NodeId(1);
        let mut checkbox = Checkbox::new(id, CheckedState::Indeterminate);
        let focus = InputEvent::SemanticAction {
            target: id,
            action: SemanticAction::Focus,
        };
        let click = InputEvent::SemanticAction {
            target: id,
            action: SemanticAction::Click,
        };

        assert!(
            checkbox
                .handle_event(&focus)
                .contains(&Effect::SetFocus(id))
        );
        let activated = checkbox.handle_event(&click);
        assert!(activated.contains(&Effect::Activated(id)));
        assert!(activated.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Checked,
        }));
        assert_eq!(checkbox.state(), CheckedState::Checked);

        let cleared = checkbox.set_disabled(true);
        assert!(cleared.contains(&Effect::ClearFocus));
        assert!(checkbox.is_disabled());
        assert!(!checkbox.is_focused());
        assert!(checkbox.handle_event(&focus).is_empty());
        assert!(checkbox.handle_event(&click).is_empty());
        assert_eq!(checkbox.state(), CheckedState::Checked);

        let enabled = checkbox.set_disabled(false);
        assert!(enabled.contains(&Effect::RequestRedraw));
        assert!(!checkbox.is_disabled());
        let toggled = checkbox.handle_event(&click);
        assert!(toggled.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Unchecked,
        }));
        assert_eq!(checkbox.state(), CheckedState::Unchecked);

        checkbox = checkbox.with_disabled(true);
        assert!(checkbox.handle_event(&focus).is_empty());
        assert!(checkbox.handle_event(&click).is_empty());
        assert!(!checkbox.is_focused());
    }
}
