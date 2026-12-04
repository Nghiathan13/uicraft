//! Inline editing with a focusable preview button, a single-line editor, and explicit
//! commit and cancel. Applications control whether moving focus also commits.
//!
//! Spec: Zag.js / Ark UI Editable Pattern + W3C WAI-ARIA 1.2 Button & Textbox

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, PlatformProfile, Point, PointerButton,
    PressBehavior, Rect, Role, SemanticAction, SemanticsNode, Size, TimerId, Timestamp,
};

use crate::TextInput;

#[derive(Debug, Clone)]
pub struct Editable {
    id: NodeId,
    committed: String,
    input: TextInput,
    press: PressBehavior,
    editing: bool,
    focused: bool,
    // A press on the background also counts, even though it has no target ID.
    outside_press: Option<Option<NodeId>>,
    disabled: bool,
    read_only: bool,
    submit_on_blur: bool,
}

impl Editable {
    pub fn new(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        let input = TextInput::single_line(id, initial, platform);
        Self {
            id,
            committed: input.text().to_owned(),
            input,
            press: PressBehavior::new(),
            editing: false,
            focused: false,
            outside_press: None,
            disabled: false,
            read_only: false,
            submit_on_blur: true,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            if self.editing {
                self.finish_edit();
            }
            self.focused = false;
            self.press.cancel();
        }
        self.disabled = disabled;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        if read_only {
            if self.editing {
                self.finish_edit();
            }
            self.focused = false;
            self.press.cancel();
        }
        self.read_only = read_only;
        self
    }

    pub fn with_submit_on_blur(mut self, submit: bool) -> Self {
        self.submit_on_blur = submit;
        self
    }

    /// Giới hạn số ký tự của bản nháp. Việc chặn nằm ở `TextInput` (đơn vị grapheme mặc định,
    /// cắt tại biên grapheme nên không bao giờ tách cụm tiếng Việt NFD / emoji ZWJ).
    pub fn with_max_length(mut self, max_len: usize) -> Self {
        self.input.set_max_length(Some(max_len));
        self
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.input = self.input.with_blink_timer(timer, interval_ms);
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub fn value(&self) -> &str {
        &self.committed
    }

    pub fn draft(&self) -> &str {
        self.input.text()
    }

    pub fn cursor(&self) -> usize {
        self.input.cursor()
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        self.input.selection_range()
    }

    pub fn preedit(&self) -> Option<&str> {
        self.input.preedit()
    }

    pub fn scroll_offset(&self) -> Point {
        self.input.scroll_offset()
    }

    pub fn editor(&self) -> &TextInput {
        &self.input
    }

    pub fn is_dragging(&self) -> bool {
        self.editing && self.input.is_dragging()
    }

    pub fn is_pressed(&self) -> bool {
        !self.editing && self.press.is_pressed(self.id)
    }

    pub fn has_outside_press(&self) -> bool {
        self.outside_press.is_some()
    }

    /// Start a text selection at the supplied index, or arm the preview button.
    pub fn pointer_down_at_index(
        &mut self,
        byte_idx: usize,
        shift: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        self.pointer_down_at_position(byte_idx, Point::default(), shift, now)
    }

    pub fn pointer_down_at_position(
        &mut self,
        byte_idx: usize,
        position: Point,
        shift: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        if self.disabled || self.read_only {
            return Vec::new();
        }
        if self.editing {
            self.outside_press = None;
            let mut effects = self.set_focused(true, now);
            effects.extend(
                self.input
                    .pointer_down_at_index(byte_idx, position, shift, now),
            );
            effects
        } else {
            self.press_view(now)
        }
    }

    pub fn pointer_move_to_index(&mut self, byte_idx: usize) -> Vec<Effect> {
        self.input.pointer_move_to_index(byte_idx)
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        self.input.pointer_up()
    }

    pub fn ensure_caret_visible_in(
        &mut self,
        caret_local: Rect,
        viewport: Size,
        padding: f64,
    ) -> Vec<Effect> {
        self.input
            .ensure_caret_visible_in(caret_local, viewport, padding)
    }

    pub const fn is_editing(&self) -> bool {
        self.editing
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Focus the editor and select the current committed title.
    pub fn begin_edit(&mut self, _now: Timestamp) -> Vec<Effect> {
        if self.disabled || self.read_only || self.editing {
            return Vec::new();
        }
        self.editing = true;
        self.focused = true;
        let mut effects = self.press.cancel();
        self.input.set_initial(self.committed.clone());
        effects.extend(self.input.set_focused(true));
        effects.extend(self.input.select_all());
        effects
    }

    /// Return to the preview and notify callers when the committed text changes.
    pub fn commit(&mut self) -> Vec<Effect> {
        if !self.editing {
            return Vec::new();
        }
        // `TextInput` đã chặn khi người dùng sửa; nội dung do app đưa vào được giữ nguyên.
        let next = self.draft().to_owned();
        let changed = self.committed != next;
        self.committed = next;
        let mut effects = self.finish_edit();
        if changed {
            effects.push(Effect::TextChanged {
                target: self.id,
                text: self.committed.clone(),
            });
        }
        effects
    }

    /// Discard the draft and return to the preview.
    pub fn cancel(&mut self, _now: Timestamp) -> Vec<Effect> {
        if !self.editing {
            return Vec::new();
        }
        self.finish_edit()
    }

    fn finish_edit(&mut self) -> Vec<Effect> {
        self.editing = false;
        self.outside_press = None;
        let mut effects = self.input.set_focused(false);
        if self.focused {
            effects.retain(|effect| *effect != Effect::ClearFocus);
        }
        self.input.set_initial(self.committed.clone());
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_focused(&mut self, focused: bool, now: Timestamp) -> Vec<Effect> {
        if self.disabled || (self.read_only && focused) || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            if self.editing {
                return self.input.set_focused(true);
            }
            return vec![Effect::SetFocus(self.id), Effect::RequestRedraw];
        }
        let mut effects = self.press.cancel();
        if self.editing {
            if self.outside_press.is_some() {
                effects.extend(self.input.set_focused(false));
            } else {
                effects.extend(self.finish_on_blur(now));
            }
        } else {
            effects.extend([Effect::ClearFocus, Effect::RequestRedraw]);
        }
        effects
    }

    fn finish_on_blur(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.submit_on_blur {
            self.commit()
        } else {
            self.cancel(now)
        }
    }

    fn release_outside(&mut self, target: Option<NodeId>, now: Timestamp) -> Vec<Effect> {
        let Some(pressed) = self.outside_press.take() else {
            return self.pointer_up();
        };
        if target != pressed {
            return self.set_focused(true, now);
        }
        if self.focused {
            self.set_focused(false, now)
        } else {
            self.finish_on_blur(now)
        }
    }

    fn press_view(&mut self, now: Timestamp) -> Vec<Effect> {
        let mut effects = self.set_focused(true, now);
        if !self.read_only {
            self.press
                .pointer_down_into(PointerButton::Primary, Some(self.id), &mut effects);
        }
        effects
    }

    fn activate_view(&mut self, mut effects: Vec<Effect>, now: Timestamp) -> Vec<Effect> {
        if effects.contains(&Effect::Activated(self.id)) {
            effects.retain(|effect| *effect != Effect::Activated(self.id));
            effects.extend(self.begin_edit(now));
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if self.editing && *target != Some(self.id) {
                    self.outside_press = Some(*target);
                    Vec::new()
                } else if *target != Some(self.id) {
                    self.set_focused(false, now)
                } else if !self.editing {
                    self.press_view(now)
                } else {
                    self.outside_press = None;
                    self.set_focused(true, now)
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if self.editing {
                    self.release_outside(*target, now)
                } else {
                    let effects = self.press.pointer_up(PointerButton::Primary, *target);
                    self.activate_view(effects, now)
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                if self.outside_press.take().is_some() && !self.focused {
                    effects.extend(self.set_focused(true, now));
                }
                effects.extend(self.input.handle_event(event, now));
                effects
            }
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true, now),
                SemanticAction::Click => self.begin_edit(now),
                SemanticAction::SetText(text) if !self.read_only => {
                    // Giống `set_text`: nội dung do app/agent đặt không bị cắt theo `max_length`.
                    self.committed = text.clone();
                    let mut effects = if self.editing {
                        self.finish_edit()
                    } else {
                        self.input.set_initial(self.committed.clone());
                        self.press.cancel()
                    };
                    effects.extend([
                        Effect::TextChanged {
                            target: self.id,
                            text: self.committed.clone(),
                        },
                        Effect::RequestRedraw,
                    ]);
                    effects
                }
                _ => Vec::new(),
            },
            _ if self.editing && self.focused => self.handle_editing_event(event, now),
            InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers,
            } if self.focused && !self.read_only && plain(*modifiers) => self.begin_edit(now),
            InputEvent::KeyDown {
                key: Key::Space,
                repeat,
                modifiers,
            } if self.focused && !self.read_only && plain(*modifiers) => {
                self.press.key_down(&Key::Space, *repeat, Some(self.id))
            }
            InputEvent::KeyUp { key } => {
                let effects = self.press.key_up(key);
                self.activate_view(effects, now)
            }
            _ => Vec::new(),
        }
    }

    fn handle_editing_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        let committing_preedit =
            matches!(event, InputEvent::ImeCommit(_)) && self.preedit().is_some();
        let mut effects = match event {
            InputEvent::KeyDown {
                key: Key::Enter,
                modifiers,
                repeat,
            } => {
                return if !repeat && plain(*modifiers) && self.preedit().is_none() {
                    self.commit()
                } else {
                    Vec::new()
                };
            }
            InputEvent::KeyDown {
                key: Key::Escape,
                modifiers,
                repeat,
            } => {
                return if *repeat || !plain(*modifiers) {
                    Vec::new()
                } else if self.preedit().is_some() {
                    self.input.handle_event(
                        &InputEvent::ImePreedit {
                            text: String::new(),
                        },
                        now,
                    )
                } else {
                    self.cancel(now)
                };
            }
            _ => self.input.handle_event(event, now),
        };
        // Draft mutations redraw the editor. Applications receive the value on commit.
        effects.retain(|effect| !matches!(effect, Effect::TextChanged { .. }));
        if committing_preedit && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let label = label.into();
        if self.editing {
            return self.input.semantics_node(label, bounds);
        }

        let title = if self.committed.is_empty() {
            label.as_ref()
        } else {
            &self.committed
        };
        let node = if self.read_only {
            SemanticsNode::new(self.id, Role::Label, title.to_owned())
        } else {
            let name = if title == label || label.is_empty() {
                format!("{title} — Edit")
            } else {
                format!("{title} — Edit {label}")
            };
            SemanticsNode::new(self.id, Role::Button, name).with_disabled(self.disabled)
        };
        node.with_bounds(bounds)
    }
}

fn plain(modifiers: Modifiers) -> bool {
    !modifiers.ctrl && !modifiers.alt && !modifiers.meta
}
