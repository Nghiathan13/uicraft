//! Primitive `NumberInput`: Ghép `TextInput`, `NumberSpin` và `PressBehavior`.
//! Dùng bộ soạn thảo một dòng để nhập số. `Enter` hoặc rời focus chốt giá trị.
//! `↑/↓` tăng giảm, `PageUp/PageDown` đi bước lớn, `Home/End` tới hai giới hạn.
//!
//! Spec: W3C WAI-ARIA APG Spinbutton Pattern + React Aria NumberField

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, NumberSpin, PlatformProfile, Point, PointerButton,
    PressBehavior, SemanticAction, TimerId, Timestamp,
};

use crate::TextInput;

#[derive(Debug, Clone)]
pub struct NumberInput {
    input: TextInput,
    inc_btn_id: NodeId,
    dec_btn_id: NodeId,
    spin: NumberSpin,
    press: PressBehavior,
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
        let platform = if cfg!(target_os = "macos") {
            PlatformProfile::MacOs
        } else {
            PlatformProfile::WindowsLinux
        };
        Self {
            input: TextInput::single_line(input_id, spin.formatted(), platform),
            inc_btn_id,
            dec_btn_id,
            spin,
            press: PressBehavior::new(),
        }
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.input = self.input.with_blink_timer(timer, interval_ms);
        self
    }

    pub fn input_id(&self) -> NodeId {
        self.input.id()
    }

    pub fn increment_id(&self) -> NodeId {
        self.inc_btn_id
    }

    pub fn decrement_id(&self) -> NodeId {
        self.dec_btn_id
    }

    pub fn editor(&self) -> &TextInput {
        &self.input
    }

    pub fn value(&self) -> f64 {
        self.spin.value()
    }

    /// Giá trị nhỏ nhất (`aria-valuemin`).
    pub fn min(&self) -> f64 {
        self.spin.min()
    }

    /// Giá trị lớn nhất (`aria-valuemax`).
    pub fn max(&self) -> f64 {
        self.spin.max()
    }

    /// Bước nhảy (`aria-valuestep`).
    pub fn step(&self) -> f64 {
        self.spin.step()
    }

    pub fn text(&self) -> &str {
        self.input.text()
    }

    pub fn is_focused(&self) -> bool {
        self.input.is_focused()
    }

    pub fn draft_value(&self) -> Option<f64> {
        let value = self.text().trim().parse::<f64>().ok()?;
        (value.is_finite() && (self.min()..=self.max()).contains(&value)).then_some(value)
    }

    pub fn is_step_enabled(&self, id: NodeId) -> bool {
        let value = self.draft_value().unwrap_or_else(|| self.value());
        (id == self.inc_btn_id && value < self.max())
            || (id == self.dec_btn_id && value > self.min())
    }

    pub fn is_step_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        self.set_focused_at(focused, Timestamp(0))
    }

    pub fn set_focused_at(&mut self, focused: bool, now: Timestamp) -> Vec<Effect> {
        let lost_focus = self.input.is_focused() && !focused;
        let mut effects = self.input.set_focused(focused);
        if lost_focus {
            effects.extend(self.press.cancel());
            effects.extend(self.commit_draft_at(now));
        }
        effects
    }

    pub fn commit_draft(&mut self) -> Vec<Effect> {
        self.commit_draft_at(Timestamp(0))
    }

    fn commit_draft_at(&mut self, now: Timestamp) -> Vec<Effect> {
        let text = self.input.text();
        let mut effects = self.spin.parse_and_commit(text).unwrap_or_default();
        self.sync_text(now, &mut effects);
        effects
    }

    fn sync_text(&mut self, now: Timestamp, effects: &mut Vec<Effect>) {
        let value = self.spin.formatted();
        if self.input.text() != value {
            effects.extend(self.input.pointer_up());
            effects.extend(self.input.handle_event(
                &InputEvent::SemanticAction {
                    target: self.input.id(),
                    action: SemanticAction::SetText(value),
                },
                now,
            ));
        }
    }

    fn step_value(&mut self, increment: bool, large: bool, now: Timestamp) -> Vec<Effect> {
        let base = self.draft_value().unwrap_or_else(|| self.value());
        let mut effects = if increment {
            self.spin.increment_from(base, large)
        } else {
            self.spin.decrement_from(base, large)
        };
        self.sync_text(now, &mut effects);
        effects
    }

    fn set_value(&mut self, value: f64, now: Timestamp) -> Vec<Effect> {
        if !value.is_finite() {
            return Vec::new();
        }
        let mut effects = self.spin.set_value(value);
        self.sync_text(now, &mut effects);
        effects
    }

    pub fn pointer_down_at_index(
        &mut self,
        index: usize,
        position: Point,
        now: Timestamp,
    ) -> Vec<Effect> {
        self.input
            .pointer_down_at_index(index, position, false, now)
    }

    pub fn pointer_move_to_index(&mut self, index: usize) -> Vec<Effect> {
        self.input.pointer_move_to_index(index)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        self.handle_event_at(event, Timestamp(0))
    }

    pub fn handle_event_at(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.input_id()) {
                    self.input.handle_event(event, now)
                } else if let Some(id) =
                    target.filter(|id| *id == self.inc_btn_id || *id == self.dec_btn_id)
                {
                    if !self.is_step_enabled(id) {
                        return Vec::new();
                    }
                    let mut effects = self.set_focused_at(true, now);
                    self.press
                        .pointer_down_into(*button, Some(id), &mut effects);
                    effects
                } else {
                    self.set_focused_at(false, now)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if effects.contains(&Effect::Activated(self.inc_btn_id)) {
                    effects.extend(self.step_value(true, false, now));
                } else if effects.contains(&Effect::Activated(self.dec_btn_id)) {
                    effects.extend(self.step_value(false, false, now));
                }
                effects.extend(self.input.handle_event(event, now));
                effects
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if self.is_focused() && !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                match key {
                    Key::ArrowUp => self.step_value(true, modifiers.shift, now),
                    Key::ArrowDown => self.step_value(false, modifiers.shift, now),
                    Key::PageUp => self.step_value(true, true, now),
                    Key::PageDown => self.step_value(false, true, now),
                    Key::Home if !modifiers.shift => self.set_value(self.min(), now),
                    Key::End if !modifiers.shift => self.set_value(self.max(), now),
                    Key::Enter => self.commit_draft_at(now),
                    _ => self.handle_edit(event, now),
                }
            }
            InputEvent::SemanticAction { target, action } if *target == self.input_id() => {
                match action {
                    SemanticAction::Increment => self.step_value(true, false, now),
                    SemanticAction::Decrement => self.step_value(false, false, now),
                    SemanticAction::SetValue(value) => self.set_value(*value, now),
                    SemanticAction::SetText(text) => text
                        .trim()
                        .parse()
                        .map_or_else(|_| Vec::new(), |value| self.set_value(value, now)),
                    _ => self.input.handle_event(event, now),
                }
            }
            InputEvent::SemanticAction { target, action }
                if *target == self.inc_btn_id || *target == self.dec_btn_id =>
            {
                if !self.is_step_enabled(*target) {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => self.set_focused_at(true, now),
                    SemanticAction::Click => {
                        let mut effects = self.set_focused_at(true, now);
                        effects.push(Effect::Activated(*target));
                        effects.extend(self.step_value(*target == self.inc_btn_id, false, now));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                effects.extend(self.input.handle_event(event, now));
                effects
            }
            _ => self.handle_edit(event, now),
        }
    }

    fn handle_edit(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::KeyDown {
                key: Key::Character(text),
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.meta && !is_numeric_text(text) => Vec::new(),
            InputEvent::KeyDown {
                key: Key::Space, ..
            } => Vec::new(),
            InputEvent::ClipboardPaste(text) if !is_numeric_text(text) => Vec::new(),
            InputEvent::ImeCommit(text) if !is_numeric_text(text) => self.input.handle_event(
                &InputEvent::ImePreedit {
                    text: String::new(),
                },
                now,
            ),
            _ => self.input.handle_event(event, now),
        }
    }
}

fn is_numeric_text(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{InvalidState, Modifiers, Rect};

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

    #[test]
    fn a_valid_edit_is_the_next_step_base_and_invalid_drafts_expose_a_safe_value() {
        let field = NodeId(1);
        let mut input = NumberInput::new(field, NodeId(2), NodeId(3), 1.0, 100.0, 1.0, 42.0);
        input.set_focused(true);
        let key = |key, modifiers| InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        };
        let primary = Modifiers {
            ctrl: cfg!(not(target_os = "macos")),
            meta: cfg!(target_os = "macos"),
            ..Default::default()
        };
        input.handle_event_at(&key(Key::Character("a".into()), primary), Timestamp(10));
        input.handle_event_at(&InputEvent::ClipboardPaste("57".into()), Timestamp(20));
        assert_eq!(input.text(), "57");
        assert_eq!(input.value(), 42.0);
        assert_eq!(
            input.semantics_node("Quantity", Rect::default()).value,
            Some(57.0)
        );
        let step = input.handle_event_at(&key(Key::ArrowUp, Modifiers::default()), Timestamp(30));
        assert_eq!(
            step.iter()
                .filter_map(|effect| match effect {
                    Effect::ValueChanged { value, .. } => Some(*value),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [58.0]
        );
        assert_eq!(input.text(), "58");

        input.handle_event_at(
            &key(
                Key::Home,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ),
            Timestamp(40),
        );
        assert_eq!(input.editor().selected_text(), "58");
        input.handle_event_at(&InputEvent::ImeCommit("199".into()), Timestamp(50));
        let invalid = input.semantics_node("Quantity", Rect::default());
        assert_eq!(invalid.value, Some(58.0));
        assert_eq!(invalid.invalid, Some(InvalidState::True));
        assert_eq!(invalid.value_text.as_deref(), Some("199"));
        input.handle_event_at(&key(Key::Enter, Modifiers::default()), Timestamp(60));
        assert_eq!(input.value(), 100.0);
        assert_eq!(input.text(), "100");
        assert_eq!(
            input.semantics_node("Quantity", Rect::default()).invalid,
            None
        );
    }

    #[test]
    fn step_buttons_cancel_on_outside_release_or_blur_and_support_semantic_actions() {
        let [field, plus, minus] = [NodeId(1), NodeId(2), NodeId(3)];
        let mut input = NumberInput::new(field, plus, minus, 1.0, 100.0, 1.0, 8.0);
        let down = InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(plus),
        };
        let up = |target| InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target,
        };
        let focus = input.handle_event(&down);
        assert!(focus.contains(&Effect::SetFocus(field)));
        assert!(input.is_step_pressed(plus));
        assert_eq!(input.value(), 8.0);
        input.handle_event(&up(Some(minus)));
        assert!(!input.is_step_pressed(plus));
        assert_eq!(input.value(), 8.0);

        input.handle_event(&down);
        input.set_focused(false);
        input.handle_event(&up(Some(plus)));
        assert_eq!(input.value(), 8.0);
        let click = input.handle_event(&InputEvent::SemanticAction {
            target: minus,
            action: SemanticAction::Click,
        });
        assert!(click.contains(&Effect::SetFocus(field)));
        assert_eq!(input.value(), 7.0);
        input.handle_event(&InputEvent::SemanticAction {
            target: field,
            action: SemanticAction::SetText("1".into()),
        });
        assert_eq!(input.value(), 1.0);
        assert!(!input.is_step_enabled(minus));
    }
}
