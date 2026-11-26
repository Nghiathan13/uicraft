//! Primitive `PasswordInput`: Bọc `TextInput` + `Disclosure` (nút hiện/ẩn mật khẩu)
//! và tích hợp sẵn guardrail `.with_secret()` cho `SemanticsNode` để `uicraft-agent` KHÔNG BAO GIỜ
//! đọc lộ mật khẩu gốc!
//!
//! Spec: React Aria / Zag.js PasswordInput + `uicraft-agent` Secret Guardrail

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, InputEvent, NodeId, PlatformProfile, PointerButton, PressBehavior, Rect,
    Role, SemanticsNode, Timestamp,
};

use crate::TextInput;

#[derive(Debug, Clone)]
pub struct PasswordInput {
    input: TextInput,
    reveal_btn_id: NodeId,
    reveal: Disclosure,
    reveal_press: PressBehavior,
}

impl PasswordInput {
    pub fn new(input_id: NodeId, reveal_btn_id: NodeId, platform: PlatformProfile) -> Self {
        Self {
            input: TextInput::single_line(input_id, "", platform),
            reveal_btn_id,
            reveal: Disclosure::new(reveal_btn_id, false),
            reveal_press: PressBehavior::new(),
        }
    }

    pub fn value(&self) -> &str {
        self.input.text()
    }

    pub fn is_revealed(&self) -> bool {
        self.reveal.is_open()
    }

    /// Chuỗi hiển thị trên màn hình: dấu chấm tròn `•` khi ẩn, văn bản gốc khi bật reveal.
    pub fn display_text(&self) -> String {
        if self.is_revealed() {
            self.input.text().to_string()
        } else {
            "•".repeat(self.input.text().chars().count())
        }
    }

    /// Xuất `SemanticsNode` đã gắn sẵn `.with_secret()` bảo vệ tuyệt đối trước AI Agent!
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.input.id(), Role::PasswordInput, label)
            .with_bounds(bounds)
            .with_text_value(self.input.text())
            .with_secret()
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. }
                if *button == PointerButton::Primary && *target == Some(self.reveal_btn_id) =>
            {
                self.reveal_press
                    .pointer_down(*button, Some(self.reveal_btn_id))
            }
            InputEvent::PointerUp { button, target, .. }
                if *button == PointerButton::Primary
                    && self.reveal_press.is_pressed(self.reveal_btn_id) =>
            {
                let mut effects = self.reveal_press.pointer_up(*button, *target);
                if effects.contains(&Effect::Activated(self.reveal_btn_id)) {
                    effects.extend(self.reveal.toggle());
                }
                effects
            }
            _ => self.input.handle_event(event, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Key, Modifiers};

    #[test]
    fn password_masks_display_toggles_reveal_and_marks_secret() {
        let mut pw = PasswordInput::new(NodeId(1), NodeId(2), PlatformProfile::WindowsLinux);
        pw.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            Timestamp(0),
        );
        for ch in ["s", "e", "c", "1"] {
            pw.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Character(ch.into()),
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                Timestamp(10),
            );
        }

        assert_eq!(pw.value(), "sec1");
        assert_eq!(pw.display_text(), "••••");

        // Bấm nút hiện mật khẩu.
        pw.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            Timestamp(20),
        );
        pw.handle_event(
            &InputEvent::PointerUp {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            Timestamp(30),
        );
        assert!(pw.is_revealed());
        assert_eq!(pw.display_text(), "sec1");

        // SemanticsNode luôn gắn cờ secret!
        let sem = pw.semantics_node("Password", Rect::default());
        assert!(sem.agent.secret);
        assert_eq!(sem.role, Role::PasswordInput);
    }
}
