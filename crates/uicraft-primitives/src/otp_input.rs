//! Primitive `OtpInput`: Ô nhập mã xác thực N ký tự (vd 6 chữ số).
//! - Gõ 1 chữ số: điền vào ô hiện tại và tự động nhảy focus sang ô kế tiếp.
//! - `Backspace`: xóa ô hiện tại; nếu ô hiện tại đang rỗng -> lùi lại xóa ô trước đó!
//! - `ClipboardPaste("123456")`: tự lọc chữ số, điền trọn bộ các ô và phát `Effect::Activated(root_id)`
//!   khi đã đủ toàn bộ N ký tự.
//!
//! Spec: Zag.js `PinInput` + WebAuthn / SMS OTP Input UX

use uicraft_behaviors::{Effect, InputEvent, Key, NodeId, PointerButton};

#[derive(Debug, Clone)]
pub struct OtpInput {
    pub(crate) root_id: NodeId,
    pub(crate) slot_ids: Vec<NodeId>,
    values: Vec<Option<char>>,
    focused_index: Option<usize>,
    numeric_only: bool,
}

impl OtpInput {
    pub fn new(root_id: NodeId, slot_ids: Vec<NodeId>, numeric_only: bool) -> Self {
        let len = slot_ids.len();
        Self {
            root_id,
            slot_ids,
            values: vec![None; len],
            focused_index: None,
            numeric_only,
        }
    }

    pub fn code(&self) -> String {
        self.values.iter().flatten().collect()
    }

    pub fn is_complete(&self) -> bool {
        !self.values.is_empty() && self.values.iter().all(Option::is_some)
    }

    pub fn focused_slot(&self) -> Option<NodeId> {
        self.focused_index
            .and_then(|i| self.slot_ids.get(i).copied())
    }

    pub fn slot_value(&self, index: usize) -> Option<char> {
        self.values.get(index).copied().flatten()
    }

    fn set_focus_index(&mut self, idx: Option<usize>) -> Vec<Effect> {
        let valid = idx.filter(|&i| i < self.slot_ids.len());
        if self.focused_index == valid {
            return Vec::new();
        }
        self.focused_index = valid;
        match valid {
            Some(i) => vec![Effect::SetFocus(self.slot_ids[i]), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    fn is_allowed(&self, ch: char) -> bool {
        if self.numeric_only {
            ch.is_ascii_digit()
        } else {
            ch.is_ascii_alphanumeric()
        }
    }

    fn emit_change_and_completion(&self, effects: &mut Vec<Effect>) {
        effects.push(Effect::TextChanged {
            target: self.root_id,
            text: self.code(),
        });
        effects.push(Effect::RequestRedraw);
        if self.is_complete() {
            effects.push(Effect::Activated(self.root_id));
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let idx = target.and_then(|id| self.slot_ids.iter().position(|&s| s == id));
                self.set_focus_index(idx)
            }
            InputEvent::ClipboardPaste(text) if self.focused_index.is_some() => {
                let start = self.focused_index.unwrap_or(0);
                let chars: Vec<char> = text.chars().filter(|&c| self.is_allowed(c)).collect();
                if chars.is_empty() {
                    return Vec::new();
                }
                let mut last_filled = start;
                for (offset, ch) in chars.into_iter().enumerate() {
                    let pos = start + offset;
                    if pos >= self.values.len() {
                        break;
                    }
                    self.values[pos] = Some(ch);
                    last_filled = pos;
                }
                let next_focus = (last_filled + 1).min(self.slot_ids.len().saturating_sub(1));
                let mut effects = self.set_focus_index(Some(next_focus));
                self.emit_change_and_completion(&mut effects);
                effects
            }
            InputEvent::KeyDown { key, .. } => {
                let Some(idx) = self.focused_index else {
                    return Vec::new();
                };
                match key {
                    Key::ArrowLeft => self.set_focus_index(Some(idx.saturating_sub(1))),
                    Key::ArrowRight => {
                        let next = (idx + 1).min(self.slot_ids.len().saturating_sub(1));
                        self.set_focus_index(Some(next))
                    }
                    Key::Backspace => {
                        let mut effects = Vec::new();
                        if self.values[idx].take().is_some() {
                            effects.push(Effect::TextChanged {
                                target: self.root_id,
                                text: self.code(),
                            });
                            effects.push(Effect::RequestRedraw);
                        } else if idx > 0 {
                            self.values[idx - 1] = None;
                            effects.extend(self.set_focus_index(Some(idx - 1)));
                            effects.push(Effect::TextChanged {
                                target: self.root_id,
                                text: self.code(),
                            });
                        }
                        effects
                    }
                    Key::Character(s) => {
                        let Some(ch) = s.chars().find(|&c| self.is_allowed(c)) else {
                            return Vec::new();
                        };
                        self.values[idx] = Some(ch);
                        let next = (idx + 1).min(self.slot_ids.len().saturating_sub(1));
                        let mut effects = self.set_focus_index(Some(next));
                        self.emit_change_and_completion(&mut effects);
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn otp_auto_advances_handles_backspace_and_paste() {
        let mut otp = OtpInput::new(
            NodeId(100),
            vec![NodeId(1), NodeId(2), NodeId(3), NodeId(4)],
            true,
        );

        // Focus vào ô đầu tiên.
        otp.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });

        // Gõ "4", "2" -> tự nhảy sang ô 3.
        for ch in ["4", "2"] {
            otp.handle_event(&InputEvent::KeyDown {
                key: Key::Character(ch.into()),
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        assert_eq!(otp.code(), "42");
        assert_eq!(otp.focused_slot(), Some(NodeId(3)));

        // Backspace ở ô 3 (đang rỗng) -> lùi về ô 2 và xóa '2'!
        otp.handle_event(&InputEvent::KeyDown {
            key: Key::Backspace,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(otp.focused_slot(), Some(NodeId(2)));
        assert_eq!(otp.code(), "4");

        // Quay lại ô 1 rồi paste "98-76" (tự lọc bỏ '-') -> hoàn tất và phát Activated(100)!
        otp.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        let effects = otp.handle_event(&InputEvent::ClipboardPaste("98-76".into()));
        assert_eq!(otp.code(), "9876");
        assert!(otp.is_complete());
        assert!(effects.contains(&Effect::Activated(NodeId(100))));
    }
}
