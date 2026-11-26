//! Primitive `NumberInput`: Ghép `NumberSpin` + `PressBehavior` (cho nút `+` và `-`).
//! Hỗ trợ tăng/giảm bằng nút bấm, `↑/↓` (kèm `Shift` cho bước lớn), `PageUp/PageDown`,
//! `Home/End`, và gõ số trực tiếp + `Backspace` + `Enter` để xác nhận.
//!
//! Spec: W3C WAI-ARIA APG Spinbutton Pattern + React Aria NumberField

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, NumberSpin, PointerButton, PressBehavior,
};

#[derive(Debug, Clone)]
pub struct NumberInput {
    pub(crate) input_id: NodeId,
    inc_btn_id: NodeId,
    dec_btn_id: NodeId,
    pub(crate) spin: NumberSpin,
    press: PressBehavior,
    focused: bool,
    draft: String,
}

impl NumberInput {
    pub fn new(
        input_id: NodeId,
        inc_btn_id: NodeId,
        dec_btn_id: NodeId,
        min: f64,
        max: f64,
        step: f64,
        initial: f64,
    ) -> Self {
        let spin = NumberSpin::new(input_id, min, max, step, initial);
        let draft = spin.formatted();
        Self {
            input_id,
            inc_btn_id,
            dec_btn_id,
            spin,
            press: PressBehavior::new(),
            focused: false,
            draft,
        }
    }

    pub fn value(&self) -> f64 {
        self.spin.value()
    }

    pub fn text(&self) -> &str {
        &self.draft
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.input_id), Effect::RequestRedraw]
        } else {
            let mut effects = self.commit_draft();
            effects.push(Effect::ClearFocus);
            effects.push(Effect::RequestRedraw);
            effects
        }
    }

    pub fn commit_draft(&mut self) -> Vec<Effect> {
        let effects = self.spin.parse_and_commit(&self.draft).unwrap_or_default();
        self.draft = self.spin.formatted();
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.input_id) {
                    self.set_focused(true)
                } else if *target == Some(self.inc_btn_id) || *target == Some(self.dec_btn_id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.press.pointer_down(*button, *target));
                    effects
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if effects.contains(&Effect::Activated(self.inc_btn_id)) {
                    effects.extend(self.spin.increment(false));
                    self.draft = self.spin.formatted();
                } else if effects.contains(&Effect::Activated(self.dec_btn_id)) {
                    effects.extend(self.spin.decrement(false));
                    self.draft = self.spin.formatted();
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers { shift, .. },
                ..
            } if self.focused => match key {
                Key::ArrowUp => {
                    let e = self.spin.increment(*shift);
                    self.draft = self.spin.formatted();
                    e
                }
                Key::ArrowDown => {
                    let e = self.spin.decrement(*shift);
                    self.draft = self.spin.formatted();
                    e
                }
                Key::PageUp => {
                    let e = self.spin.increment(true);
                    self.draft = self.spin.formatted();
                    e
                }
                Key::PageDown => {
                    let e = self.spin.decrement(true);
                    self.draft = self.spin.formatted();
                    e
                }
                Key::Home => {
                    let e = self.spin.set_min();
                    self.draft = self.spin.formatted();
                    e
                }
                Key::End => {
                    let e = self.spin.set_max();
                    self.draft = self.spin.formatted();
                    e
                }
                Key::Enter => {
                    let mut e = self.commit_draft();
                    e.push(Effect::RequestRedraw);
                    e
                }
                Key::Backspace => {
                    self.draft.pop();
                    vec![Effect::RequestRedraw]
                }
                Key::Character(s) => {
                    let allowed = s
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '.' || c == '-');
                    if allowed {
                        self.draft.push_str(s);
                        vec![Effect::RequestRedraw]
                    } else {
                        Vec::new()
                    }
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

    #[test]
    fn number_input_supports_typing_buttons_and_shift_arrow() {
        let mut ni = NumberInput::new(NodeId(1), NodeId(2), NodeId(3), 0.0, 100.0, 1.0, 10.0);
        ni.set_focused(true);

        // Shift+ArrowUp -> +10 = 20.
        ni.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowUp,
            repeat: false,
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
        });
        assert_eq!(ni.value(), 20.0);

        // Xóa 2 ký tự "20", gõ "45", Enter -> commit 45.
        for k in [
            Key::Backspace,
            Key::Backspace,
            Key::Character("4".into()),
            Key::Character("5".into()),
            Key::Enter,
        ] {
            ni.handle_event(&InputEvent::KeyDown {
                key: k,
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        assert_eq!(ni.value(), 45.0);
        assert_eq!(ni.text(), "45");
    }
}
