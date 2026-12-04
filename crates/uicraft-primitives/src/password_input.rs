//! Primitive `PasswordInput`: Bọc `TextInput` + `Disclosure` (nút hiện/ẩn mật khẩu)
//! và tích hợp sẵn guardrail `.with_secret()` cho `SemanticsNode` để `uicraft-agent` KHÔNG BAO GIỜ
//! đọc lộ mật khẩu gốc!
//!
//! Spec: W3C WAI-ARIA 1.2 + WCAG 2.2 + React Aria / Zag.js PasswordInput + `uicraft-agent` Secret Guardrail

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, PointerButton,
    PressBehavior, Rect, Role, SemanticAction, SemanticsNode, TimerId, Timestamp,
};

use crate::TextInput;

const MASK_CHAR: char = '•';
const MASK_CHAR_UTF8_LEN: usize = MASK_CHAR.len_utf8();

fn clamp_char_boundary(text: &str, idx: usize) -> usize {
    let mut i = idx.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

#[derive(Debug, Clone)]
pub struct PasswordInput {
    input: TextInput,
    platform: PlatformProfile,
    reveal_btn_id: NodeId,
    reveal: Disclosure,
    reveal_press: PressBehavior,
    reveal_focused: bool,
}

impl PasswordInput {
    pub fn new(input_id: NodeId, reveal_btn_id: NodeId, platform: PlatformProfile) -> Self {
        Self {
            input: TextInput::single_line(input_id, "", platform),
            platform,
            reveal_btn_id,
            reveal: Disclosure::new(reveal_btn_id, false),
            reveal_press: PressBehavior::new(),
            reveal_focused: false,
        }
    }

    pub fn with_initial(mut self, initial: impl Into<String>) -> Self {
        self.input.set_initial(initial);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.input = self.input.with_disabled(disabled);
        if disabled {
            self.reveal_focused = false;
            let _ = self.reveal_press.cancel();
        }
        self
    }

    pub fn with_readonly(mut self, readonly: bool) -> Self {
        self.input = self.input.with_readonly(readonly);
        self
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.input = self.input.with_blink_timer(timer, interval_ms);
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.is_disabled() == disabled {
            return Vec::new();
        }
        let mut effects = self.input.set_disabled(disabled);
        if disabled {
            if self.reveal_focused {
                self.reveal_focused = false;
                if !effects.contains(&Effect::ClearFocus) {
                    effects.push(Effect::ClearFocus);
                }
            }
            let _ = self.reveal_press.cancel();
        }
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_readonly(&mut self, readonly: bool) -> Vec<Effect> {
        self.input.set_readonly(readonly)
    }

    pub fn set_revealed(&mut self, revealed: bool) -> Vec<Effect> {
        self.reveal.set_open(revealed)
    }

    pub fn input_id(&self) -> NodeId {
        self.input.id()
    }

    pub fn reveal_btn_id(&self) -> NodeId {
        self.reveal_btn_id
    }

    pub fn value(&self) -> &str {
        self.input.text()
    }

    pub fn is_revealed(&self) -> bool {
        self.reveal.is_open()
    }

    pub const fn is_disabled(&self) -> bool {
        self.input.is_disabled()
    }

    pub const fn is_readonly(&self) -> bool {
        self.input.is_readonly()
    }

    pub fn is_input_focused(&self) -> bool {
        self.input.is_focused()
    }

    pub const fn is_reveal_focused(&self) -> bool {
        self.reveal_focused
    }

    pub fn is_focused(&self) -> bool {
        self.input.is_focused() || self.reveal_focused
    }

    pub fn is_reveal_pressed(&self) -> bool {
        self.reveal_press.is_pressed(self.reveal_btn_id)
    }

    pub fn is_dragging(&self) -> bool {
        self.input.is_dragging()
    }

    pub fn is_caret_visible(&self) -> bool {
        self.input.is_caret_visible()
    }

    pub fn cursor(&self) -> usize {
        self.input.cursor()
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        self.input.selection_range()
    }

    pub fn selected_text(&self) -> &str {
        self.input.selected_text()
    }

    pub fn preedit(&self) -> Option<&str> {
        self.input.preedit()
    }

    /// Chuỗi hiển thị trên màn hình: dấu chấm tròn `•` khi ẩn, văn bản gốc khi bật reveal.
    pub fn display_text(&self) -> String {
        if self.is_revealed() {
            self.input.text().to_string()
        } else {
            "•".repeat(self.input.text().chars().count())
        }
    }

    pub fn display_preedit(&self) -> Option<String> {
        self.input.preedit().map(|pre| {
            if self.is_revealed() {
                pre.to_string()
            } else {
                "•".repeat(pre.chars().count())
            }
        })
    }

    fn raw_to_display_byte(&self, raw_idx: usize) -> usize {
        let raw = self.input.text();
        let clamped = clamp_char_boundary(raw, raw_idx);
        if self.is_revealed() {
            clamped
        } else {
            raw[..clamped].chars().count() * MASK_CHAR_UTF8_LEN
        }
    }

    pub fn display_cursor(&self) -> usize {
        self.raw_to_display_byte(self.input.cursor())
    }

    pub fn display_selection_range(&self) -> Option<(usize, usize)> {
        self.input.selection_range().map(|(start, end)| {
            (
                self.raw_to_display_byte(start),
                self.raw_to_display_byte(end),
            )
        })
    }

    pub fn display_index_to_raw(&self, display_idx: usize) -> usize {
        let raw = self.input.text();
        if self.is_revealed() {
            clamp_char_boundary(raw, display_idx)
        } else {
            let char_idx = display_idx / MASK_CHAR_UTF8_LEN;
            raw.char_indices()
                .nth(char_idx)
                .map_or(raw.len(), |(byte_idx, _)| byte_idx)
        }
    }

    pub fn pointer_down_at_display_index(
        &mut self,
        display_idx: usize,
        position: Point,
        shift: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        if self.is_disabled() {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if self.reveal_focused {
            self.reveal_focused = false;
            self.reveal_press.cancel_into(&mut effects);
        }
        let raw_idx = self.display_index_to_raw(display_idx);
        effects.extend(
            self.input
                .pointer_down_at_index(raw_idx, position, shift, now),
        );
        effects
    }

    pub fn pointer_move_to_display_index(&mut self, display_idx: usize) -> Vec<Effect> {
        if self.is_disabled() {
            return Vec::new();
        }
        let raw_idx = self.display_index_to_raw(display_idx);
        self.input.pointer_move_to_index(raw_idx)
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        self.input.pointer_up()
    }

    pub fn set_input_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.is_disabled() && focused {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if focused && self.reveal_focused {
            self.reveal_focused = false;
            self.reveal_press.cancel_into(&mut effects);
        }
        effects.extend(self.input.set_focused(focused));
        effects
    }

    pub fn set_reveal_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.is_disabled() && focused {
            return Vec::new();
        }
        if self.reveal_focused == focused {
            return Vec::new();
        }
        let mut effects = Vec::new();
        if focused {
            if self.input.is_focused() {
                effects.extend(
                    self.input
                        .set_focused(false)
                        .into_iter()
                        .filter(|effect| *effect != Effect::ClearFocus),
                );
            }
            self.reveal_focused = true;
            effects.push(Effect::SetFocus(self.reveal_btn_id));
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        } else {
            self.reveal_focused = false;
            self.reveal_press.cancel_into(&mut effects);
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        }
        effects
    }

    pub fn reveal_label(&self) -> &'static str {
        if self.is_revealed() {
            "Hide password"
        } else {
            "Show password"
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
            .with_disabled(self.is_disabled())
            .with_read_only(self.is_readonly())
            .with_secret()
    }

    pub fn reveal_semantics_node(&self, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(self.reveal_btn_id, Role::Button, self.reveal_label())
            .with_bounds(bounds)
            .with_controls([self.input.id()])
            .with_disabled(self.is_disabled())
    }

    pub fn semantics_nodes(
        &self,
        input_label: impl Into<Cow<'static, str>>,
        input_bounds: Rect,
        reveal_bounds: Rect,
    ) -> [SemanticsNode; 2] {
        [
            self.semantics_node(input_label, input_bounds),
            self.reveal_semantics_node(reveal_bounds),
        ]
    }

    fn is_primary(&self, modifiers: Modifiers) -> bool {
        match self.platform {
            PlatformProfile::MacOs => modifiers.meta,
            PlatformProfile::WindowsLinux => modifiers.ctrl,
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if matches!(event, InputEvent::WindowFocused(false)) {
            let mut effects = self.reveal_press.cancel();
            effects.extend(self.input.handle_event(event, now));
            return effects;
        }
        if self.is_disabled() {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if *target == Some(self.reveal_btn_id) {
                    let mut effects = self.set_reveal_focused(true);
                    self.reveal_press.pointer_down_into(
                        PointerButton::Primary,
                        Some(self.reveal_btn_id),
                        &mut effects,
                    );
                    effects
                } else if *target == Some(self.input.id()) {
                    self.set_input_focused(true)
                } else if self.reveal_focused {
                    self.set_reveal_focused(false)
                } else {
                    let mut effects = self.reveal_press.cancel();
                    effects.extend(self.input.set_focused(false));
                    effects
                }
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
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if self.reveal_focused => {
                if !*repeat
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.meta
                    && matches!(key, Key::Enter | Key::Space)
                {
                    let mut effects = vec![Effect::Activated(self.reveal_btn_id)];
                    effects.extend(self.reveal.toggle());
                    effects
                } else {
                    Vec::new()
                }
            }
            InputEvent::SemanticAction { target, action } if *target == self.reveal_btn_id => {
                match action {
                    SemanticAction::Focus => self.set_reveal_focused(true),
                    SemanticAction::Click => {
                        let mut effects = vec![Effect::Activated(self.reveal_btn_id)];
                        effects.extend(self.reveal.toggle());
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } if *target == self.input.id() => {
                match action {
                    SemanticAction::Focus => self.set_input_focused(true),
                    SemanticAction::SetText(_) => self.input.handle_event(event, now),
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if !self.is_revealed()
                    && self.input.is_focused()
                    && self.is_primary(*modifiers)
                    && matches!(
                        key,
                        Key::Character(c)
                            if c.eq_ignore_ascii_case("c") || c.eq_ignore_ascii_case("x")
                    ) =>
            {
                Vec::new()
            }
            _ => self.input.handle_event(event, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{SemanticsTree, audit_semantics_tree};

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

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

    #[test]
    fn masked_password_blocks_copy_and_cut_until_revealed() {
        for (platform, primary) in [
            (
                PlatformProfile::WindowsLinux,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
            (
                PlatformProfile::MacOs,
                Modifiers {
                    meta: true,
                    ..Default::default()
                },
            ),
        ] {
            let mut pw =
                PasswordInput::new(NodeId(10), NodeId(11), platform).with_initial("s3cr3t");
            pw.set_input_focused(true);
            pw.handle_event(
                &key_down(Key::Character("a".into()), primary),
                Timestamp(10),
            );
            assert_eq!(pw.selected_text(), "s3cr3t");

            let copy_masked = pw.handle_event(
                &key_down(Key::Character("c".into()), primary),
                Timestamp(20),
            );
            assert!(copy_masked.is_empty());

            let cut_masked = pw.handle_event(
                &key_down(Key::Character("x".into()), primary),
                Timestamp(30),
            );
            assert!(cut_masked.is_empty());
            assert_eq!(pw.value(), "s3cr3t");

            pw.set_revealed(true);
            let copy_revealed = pw.handle_event(
                &key_down(Key::Character("c".into()), primary),
                Timestamp(40),
            );
            assert!(copy_revealed.contains(&Effect::CopyToClipboard("s3cr3t".into())));

            let cut_revealed = pw.handle_event(
                &key_down(Key::Character("x".into()), primary),
                Timestamp(50),
            );
            assert!(cut_revealed.contains(&Effect::CopyToClipboard("s3cr3t".into())));
            assert_eq!(pw.value(), "");
        }
    }

    #[test]
    fn utf8_multibyte_passwords_map_display_cursor_selection_and_pointer_indices_safely() {
        let secret = "mật khẩu🔑";
        let mut pw = PasswordInput::new(NodeId(20), NodeId(21), PlatformProfile::WindowsLinux)
            .with_initial(secret);

        assert_eq!(pw.display_text(), "•••••••••");
        assert_eq!(pw.cursor(), secret.len());
        assert_eq!(pw.display_cursor(), "•••••••••".len());

        // Byte indices in `secret`:
        // 'm'(0..1), 'ậ'(1..4), 't'(4..5), ' '(5..6), 'k'(6..7), 'h'(7..8), 'ẩ'(8..11), 'u'(11..12), '🔑'(12..16)
        // Click at display bullet 1 ('ậ', display byte 3..6) and drag to bullet 8 ('u' end, display byte 24).
        let down = pw.pointer_down_at_display_index(3, Point::default(), false, Timestamp(10));
        assert!(down.contains(&Effect::CapturePointer(NodeId(20))));
        assert_eq!(pw.cursor(), 1);
        assert_eq!(pw.display_cursor(), 3);

        pw.pointer_move_to_display_index(24);
        assert_eq!(pw.selection_range(), Some((1, 12)));
        assert_eq!(pw.selected_text(), "ật khẩu");
        assert_eq!(pw.display_selection_range(), Some((3, 24)));
        pw.pointer_up();

        // Masked preedit maps by char count, revealed preedit preserves text.
        pw.handle_event(
            &InputEvent::ImePreedit {
                text: "với".into()
            },
            Timestamp(20),
        );
        assert_eq!(pw.preedit(), Some("với"));
        assert_eq!(pw.display_preedit().as_deref(), Some("•••"));

        pw.set_revealed(true);
        assert_eq!(pw.display_text(), secret);
        assert_eq!(pw.display_cursor(), 12);
        assert_eq!(pw.display_selection_range(), Some((1, 12)));
        assert_eq!(pw.display_preedit().as_deref(), Some("với"));

        // Non-boundary indices clamp cleanly without panicking.
        assert_eq!(pw.display_index_to_raw(2), 1);
        assert_eq!(pw.display_index_to_raw(999), secret.len());
    }

    #[test]
    fn reveal_button_toggles_on_enter_and_space_and_ignores_modifier_chords() {
        let mut pw = PasswordInput::new(NodeId(30), NodeId(31), PlatformProfile::WindowsLinux)
            .with_initial("abc");
        let focus = pw.set_reveal_focused(true);
        assert!(pw.is_reveal_focused());
        assert!(!pw.is_input_focused());
        assert!(focus.contains(&Effect::SetFocus(NodeId(31))));

        // Modifier chords must not toggle reveal.
        for chord in [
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
            let eff = pw.handle_event(&key_down(Key::Space, chord), Timestamp(10));
            assert!(eff.is_empty());
            assert!(!pw.is_revealed());
        }

        // Key repeat must not flicker reveal state.
        let repeat_eff = pw.handle_event(
            &InputEvent::KeyDown {
                key: Key::Space,
                repeat: true,
                modifiers: Modifiers::default(),
            },
            Timestamp(15),
        );
        assert!(repeat_eff.is_empty());

        let space = pw.handle_event(&key_down(Key::Space, Modifiers::default()), Timestamp(20));
        assert!(pw.is_revealed());
        assert!(space.contains(&Effect::Activated(NodeId(31))));
        assert!(space.contains(&Effect::OpenChanged {
            target: NodeId(31),
            open: true,
        }));
        assert_eq!(pw.reveal_label(), "Hide password");

        let enter = pw.handle_event(&key_down(Key::Enter, Modifiers::default()), Timestamp(30));
        assert!(!pw.is_revealed());
        assert!(enter.contains(&Effect::Activated(NodeId(31))));
        assert!(enter.contains(&Effect::OpenChanged {
            target: NodeId(31),
            open: false,
        }));
        assert_eq!(pw.reveal_label(), "Show password");
    }

    #[test]
    fn disabled_blocks_all_input_and_set_disabled_cleans_up_state() {
        let mut pw = PasswordInput::new(NodeId(40), NodeId(41), PlatformProfile::WindowsLinux)
            .with_initial("secret")
            .with_blink_timer(TimerId(7), 530);
        pw.pointer_down_at_display_index(0, Point::default(), false, Timestamp(10));
        assert!(pw.is_input_focused());
        assert!(pw.is_dragging());
        assert!(pw.is_caret_visible());

        let dis = pw.set_disabled(true);
        assert!(pw.is_disabled());
        assert!(!pw.is_focused());
        assert!(!pw.is_dragging());
        assert!(!pw.is_caret_visible());
        assert!(dis.contains(&Effect::ClearFocus));
        assert!(dis.contains(&Effect::ReleasePointer(NodeId(40))));
        assert!(dis.contains(&Effect::CancelTimer(TimerId(7))));

        assert!(pw.set_input_focused(true).is_empty());
        assert!(pw.set_reveal_focused(true).is_empty());
        assert!(
            pw.pointer_down_at_display_index(0, Point::default(), false, Timestamp(20))
                .is_empty()
        );
        for ev in [
            InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(41)),
            },
            key_down(Key::Character("z".into()), Modifiers::default()),
            InputEvent::ImeCommit("x".into()),
            InputEvent::ClipboardPaste("y".into()),
            InputEvent::SemanticAction {
                target: NodeId(40),
                action: SemanticAction::Focus,
            },
            InputEvent::SemanticAction {
                target: NodeId(40),
                action: SemanticAction::SetText("hack".into()),
            },
            InputEvent::SemanticAction {
                target: NodeId(41),
                action: SemanticAction::Click,
            },
        ] {
            assert!(pw.handle_event(&ev, Timestamp(30)).is_empty());
        }
        assert_eq!(pw.value(), "secret");
        assert!(!pw.is_revealed());
        assert!(!pw.is_focused());
    }

    #[test]
    fn readonly_blocks_edits_while_allowing_reveal_and_semantics_stay_secret() {
        let mut pw = PasswordInput::new(NodeId(50), NodeId(51), PlatformProfile::WindowsLinux)
            .with_initial("ro_pass")
            .with_readonly(true);
        pw.set_input_focused(true);
        pw.handle_event(
            &key_down(Key::Character("X".into()), Modifiers::default()),
            Timestamp(10),
        );
        pw.handle_event(&InputEvent::ImeCommit("Y".into()), Timestamp(20));
        pw.handle_event(&InputEvent::ClipboardPaste("Z".into()), Timestamp(30));
        assert_eq!(pw.value(), "ro_pass");

        // Reveal toggle still works on read-only password.
        let click = pw.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(51),
                action: SemanticAction::Click,
            },
            Timestamp(40),
        );
        assert!(click.contains(&Effect::Activated(NodeId(51))));
        assert!(pw.is_revealed());

        let [input_sem, reveal_sem] =
            pw.semantics_nodes("Password", Rect::default(), Rect::default());
        assert_eq!(input_sem.role, Role::PasswordInput);
        assert!(input_sem.read_only);
        assert!(input_sem.agent.secret);
        assert_eq!(reveal_sem.role, Role::Button);
        assert_eq!(reveal_sem.label, "Hide password");
        assert_eq!(reveal_sem.controls, vec![NodeId(50)]);
        assert_eq!(reveal_sem.pressed, None);

        let mut tree = SemanticsTree::new(NodeId(0));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "Auth")
                .with_children([NodeId(50), NodeId(51)]),
        );
        tree.push(input_sem);
        tree.push(reveal_sem);
        assert!(audit_semantics_tree(&tree).is_empty());
    }
}
