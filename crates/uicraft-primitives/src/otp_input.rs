//! Primitive `OtpInput`: Ô nhập mã xác thực N ký tự (vd 6 chữ số).
//! - Gõ 1 chữ số: điền vào ô hiện tại và tự động nhảy focus sang ô kế tiếp.
//! - `Backspace`: xóa ô hiện tại; nếu ô hiện tại đang rỗng -> lùi lại xóa ô trước đó!
//! - `ClipboardPaste("123456")`: tự lọc chữ số, điền trọn bộ các ô và phát `Effect::Activated(root_id)`
//!   khi đã đủ toàn bộ N ký tự.
//!
//! Spec: Zag.js `PinInput` + WebAuthn / SMS OTP Input UX

use uicraft_behaviors::{
    CaretBlink, Effect, InputEvent, Key, NodeId, PointerButton, SemanticAction, TimerId,
};

#[derive(Debug, Clone)]
pub struct OtpInput {
    pub(crate) root_id: NodeId,
    pub(crate) slot_ids: Vec<NodeId>,
    values: Vec<Option<char>>,
    focused_index: Option<usize>,
    pub(crate) numeric_only: bool,
    masked: bool,
    caret: CaretBlink,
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
            masked: false,
            caret: CaretBlink::default(),
        }
    }

    /// Bật chế độ ẩn ký tự PIN/bảo mật (Zag.js `PinInput` `mask`):
    /// - [`Self::display_slot`] trả `'•'` thay cho ký tự thật.
    /// - [`Self::semantics_nodes`] tự động dùng `Role::PasswordInput` + `.with_secret()`
    ///   để bảo vệ tuyệt đối trước AI Agent (`uicraft-agent`).
    pub const fn with_mask(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    pub const fn is_masked(&self) -> bool {
        self.masked
    }

    pub fn set_masked(&mut self, masked: bool) -> Vec<Effect> {
        if self.masked == masked {
            return Vec::new();
        }
        self.masked = masked;
        vec![Effect::RequestRedraw]
    }

    pub fn code(&self) -> String {
        self.values.iter().flatten().collect()
    }

    pub const fn root_id(&self) -> NodeId {
        self.root_id
    }

    pub fn slot_ids(&self) -> &[NodeId] {
        &self.slot_ids
    }

    /// The first unfinished slot for a host's sequential focus order.
    pub fn entry_slot(&self) -> Option<NodeId> {
        self.values
            .iter()
            .position(Option::is_none)
            .and_then(|index| self.slot_ids.get(index).copied())
            .or_else(|| self.slot_ids.first().copied())
    }

    pub fn is_complete(&self) -> bool {
        !self.values.is_empty() && self.values.iter().all(Option::is_some)
    }

    pub fn focused_slot(&self) -> Option<NodeId> {
        self.focused_index
            .and_then(|i| self.slot_ids.get(i).copied())
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.caret = self.caret.with_timer(timer, interval_ms);
        self
    }

    pub fn is_caret_visible(&self) -> bool {
        self.focused_index.is_some() && self.caret.is_visible()
    }

    pub fn set_focused(&mut self, slot: Option<NodeId>) -> Vec<Effect> {
        let index = slot.and_then(|id| self.slot_ids.iter().position(|&slot| slot == id));
        self.set_focus_index(index)
    }

    pub fn slot_value(&self, index: usize) -> Option<char> {
        self.values.get(index).copied().flatten()
    }

    /// Ký tự hiển thị lên giao diện: trả `Some('•')` nếu ô có giá trị và đang bật `mask`.
    pub fn display_slot(&self, index: usize) -> Option<char> {
        self.slot_value(index)
            .map(|ch| if self.masked { '•' } else { ch })
    }

    fn set_focus_index(&mut self, idx: Option<usize>) -> Vec<Effect> {
        let valid = idx.filter(|&i| i < self.slot_ids.len());
        if self.focused_index == valid {
            return Vec::new();
        }
        self.focused_index = valid;
        let focus = valid.map_or(Effect::ClearFocus, |i| Effect::SetFocus(self.slot_ids[i]));
        let mut effects = vec![focus, Effect::RequestRedraw];
        if valid.is_some() {
            self.caret.restart(&mut effects);
        } else {
            self.caret.stop(&mut effects);
        }
        effects
    }

    fn is_allowed(&self, ch: char) -> bool {
        if self.numeric_only {
            ch.is_ascii_digit()
        } else {
            ch.is_ascii_alphanumeric()
        }
    }

    fn emit_change(&self, effects: &mut Vec<Effect>) {
        effects.push(Effect::TextChanged {
            target: self.root_id,
            text: self.code(),
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
    }

    fn replace_from(&mut self, start: usize, chars: impl IntoIterator<Item = char>) -> Vec<Effect> {
        let mut changed = false;
        let mut next = start;
        for (slot, ch) in self.values[start..].iter_mut().zip(chars) {
            changed |= *slot != Some(ch);
            *slot = Some(ch);
            next += 1;
        }
        if next == start {
            return Vec::new();
        }
        let target = Some(next.min(self.slot_ids.len() - 1));
        let same_slot = self.focused_index == target;
        let mut effects = self.set_focus_index(target);
        if same_slot {
            self.caret.restart(&mut effects);
        }
        if changed {
            self.emit_change(&mut effects);
        }
        if self.is_complete() {
            effects.push(Effect::Activated(self.root_id));
        }
        effects
    }

    fn insert_code(&mut self, index: usize, text: &str) -> Vec<Effect> {
        let chars: Vec<char> = text
            .chars()
            .filter(|ch| self.is_allowed(*ch))
            .take(self.values.len())
            .collect();
        // A whole code replaces every slot regardless of which field has focus.
        let start = if chars.len() == self.values.len() {
            0
        } else {
            index
        };
        self.replace_from(start, chars)
    }

    fn clear_slot(&mut self, index: usize, mut effects: Vec<Effect>) -> Vec<Effect> {
        if self.values[index].take().is_some() {
            self.emit_change(&mut effects);
        }
        if !effects
            .iter()
            .any(|effect| matches!(effect, Effect::SetFocus(_)))
        {
            self.caret.restart(&mut effects);
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if target.is_some() && *target == self.focused_slot() {
                    let mut effects = Vec::new();
                    self.caret.restart(&mut effects);
                    effects
                } else {
                    self.set_focused(*target)
                }
            }
            InputEvent::TimerFired(_) | InputEvent::WindowFocused(_) => {
                self.caret.handle_event(event, self.focused_index.is_some())
            }
            InputEvent::ClipboardPaste(text) | InputEvent::ImeCommit(text) => self
                .focused_index
                .map_or_else(Vec::new, |index| self.insert_code(index, text)),
            InputEvent::SemanticAction { target, action } => {
                let Some(index) = self.slot_ids.iter().position(|id| id == target) else {
                    return Vec::new();
                };
                match action {
                    SemanticAction::Focus => self.set_focus_index(Some(index)),
                    SemanticAction::SetText(text) if text.is_empty() => {
                        let effects = self.set_focus_index(Some(index));
                        self.clear_slot(index, effects)
                    }
                    SemanticAction::SetText(text) => self.insert_code(index, text),
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                let Some(idx) = self.focused_index else {
                    return Vec::new();
                };
                match key {
                    Key::ArrowLeft => self.set_focus_index(Some(idx.saturating_sub(1))),
                    Key::ArrowRight => {
                        let next = (idx + 1).min(self.slot_ids.len().saturating_sub(1));
                        self.set_focus_index(Some(next))
                    }
                    Key::Home => self.set_focus_index(Some(0)),
                    Key::End => self.set_focus_index(Some(self.values.len() - 1)),
                    Key::Delete => self.clear_slot(idx, Vec::new()),
                    Key::Backspace => {
                        if self.values[idx].is_none() && idx > 0 {
                            let effects = self.set_focus_index(Some(idx - 1));
                            self.clear_slot(idx - 1, effects)
                        } else {
                            self.clear_slot(idx, Vec::new())
                        }
                    }
                    Key::Character(s) => {
                        let Some(ch) = s.chars().find(|&c| self.is_allowed(c)) else {
                            return Vec::new();
                        };
                        self.replace_from(idx, [ch])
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

    #[test]
    fn otp_accepts_whole_pastes_from_any_slot_and_partial_pastes_at_focus() {
        let root = NodeId(10);
        let slots = [
            NodeId(1),
            NodeId(2),
            NodeId(3),
            NodeId(4),
            NodeId(5),
            NodeId(6),
        ];
        let mut otp = OtpInput::new(root, slots.to_vec(), true);
        assert_eq!(otp.entry_slot(), Some(slots[0]));
        otp.set_focused(Some(slots[4]));
        let paste = InputEvent::ClipboardPaste("1 2-3 4-5 6".into());
        let effects = otp.handle_event(&paste);
        assert!(effects.contains(&Effect::Activated(root)));
        assert_eq!(otp.code(), "123456");
        assert_eq!(otp.focused_slot(), Some(slots[5]));
        assert_eq!(otp.handle_event(&paste), [Effect::Activated(root)]);

        otp.set_focused(Some(slots[2]));
        otp.handle_event(&InputEvent::ClipboardPaste("9x8".into()));
        assert_eq!(otp.code(), "129856");
        assert_eq!(otp.focused_slot(), Some(slots[4]));
        otp.handle_event(&InputEvent::ImeCommit("07".into()));
        assert_eq!(otp.code(), "129807");
        otp.handle_event(&InputEvent::SemanticAction {
            target: slots[3],
            action: SemanticAction::SetText("654321".into()),
        });
        assert_eq!(otp.code(), "654321");
        otp.handle_event(&InputEvent::SemanticAction {
            target: slots[1],
            action: SemanticAction::SetText(String::new()),
        });
        assert_eq!(otp.slot_value(1), None);
        assert_eq!(otp.entry_slot(), Some(slots[1]));
        assert_eq!(otp.focused_slot(), Some(slots[1]));
    }

    #[test]
    fn otp_mask_mode_hides_display_and_marks_semantics_secret() {
        use uicraft_behaviors::{Rect, Role};

        let mut pin = OtpInput::new(
            NodeId(200),
            vec![NodeId(11), NodeId(12), NodeId(13), NodeId(14)],
            true,
        )
        .with_mask(true);
        assert!(pin.is_masked());

        pin.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        pin.handle_event(&InputEvent::ClipboardPaste("2468".into()));
        assert_eq!(pin.code(), "2468");
        assert_eq!(pin.slot_value(0), Some('2'));
        assert_eq!(pin.display_slot(0), Some('•'));
        assert_eq!(pin.display_slot(3), Some('•'));

        let nodes = pin.semantics_nodes("PIN Code", |_| Rect::default());
        assert_eq!(nodes.len(), 5);
        for slot in &nodes[1..] {
            assert_eq!(slot.role, Role::PasswordInput);
            assert!(slot.agent.secret);
            assert_eq!(slot.text_value.as_deref(), Some("•"));
        }

        // Tắt mask -> hiển thị lại ký tự gốc và chuyển về TextInput.
        assert!(!pin.set_masked(false).is_empty());
        assert_eq!(pin.display_slot(0), Some('2'));
        let unmasked_nodes = pin.semantics_nodes("PIN Code", |_| Rect::default());
        assert_eq!(unmasked_nodes[1].role, Role::TextInput);
        assert!(!unmasked_nodes[1].agent.secret);
    }
}
