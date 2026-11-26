//! Primitive `Editable` (Inline Click-to-Edit chuẩn Reka UI / Ark UI / Notion):
//! - Chuyển mượt giữa chế độ xem (`Preview`) và chế độ sửa (`Editing`).
//! - `Enter` lưu giá trị mới (`Effect::TextChanged`), `Escape` hủy và khôi phục bản gốc trước khi sửa.
//! - Hỗ trợ `double_click_to_edit`, `submit_on_blur`, `max_length`, `read_only`, `disabled` & Auto-Semantics.
//!
//! Spec: Ark UI / Zag.js / Reka UI Editable (Inline Click-to-Edit)

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PlatformProfile, Point, PointerButton, Rect, Role,
    SemanticAction, SemanticsNode, Size, TextBuffer, Timestamp, ensure_caret_visible,
};

#[derive(Debug, Clone)]
pub struct Editable {
    id: NodeId,
    committed: String,
    buffer: TextBuffer,
    platform: PlatformProfile,
    editing: bool,
    focused: bool,
    disabled: bool,
    read_only: bool,
    submit_on_blur: bool,
    max_length: Option<usize>,
    scroll_offset: Point,
    dragging: bool,
}

impl Editable {
    pub fn new(id: NodeId, initial: impl Into<String>, platform: PlatformProfile) -> Self {
        let val = initial.into();
        Self {
            id,
            committed: val.clone(),
            buffer: TextBuffer::new(id, val, false),
            platform,
            editing: false,
            focused: false,
            disabled: false,
            read_only: false,
            submit_on_blur: true,
            max_length: None,
            scroll_offset: Point { x: 0.0, y: 0.0 },
            dragging: false,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_submit_on_blur(mut self, submit: bool) -> Self {
        self.submit_on_blur = submit;
        self
    }

    pub fn with_max_length(mut self, max_len: usize) -> Self {
        self.max_length = Some(max_len);
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub fn value(&self) -> &str {
        &self.committed
    }

    pub fn draft(&self) -> &str {
        self.buffer.text()
    }

    pub fn cursor(&self) -> usize {
        self.buffer.cursor()
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        self.buffer.selection_range()
    }

    pub fn preedit(&self) -> Option<&str> {
        self.buffer.preedit()
    }

    pub fn scroll_offset(&self) -> Point {
        self.scroll_offset
    }

    /// Đặt con trỏ chuột (hoặc bắt đầu kéo chọn) trong lúc `Editable` đang ở chế độ chỉnh sửa.
    pub fn pointer_down_at_index(
        &mut self,
        byte_idx: usize,
        shift: bool,
        now: Timestamp,
    ) -> Vec<Effect> {
        if self.disabled || self.read_only {
            return Vec::new();
        }
        if !self.editing {
            return self.begin_edit(now);
        }
        self.dragging = true;
        let mut eff = self.buffer.set_cursor_at(byte_idx, shift);
        eff.push(Effect::CapturePointer(self.id));
        eff
    }

    pub fn pointer_move_to_index(&mut self, byte_idx: usize) -> Vec<Effect> {
        if !self.editing || !self.dragging {
            return Vec::new();
        }
        self.buffer.extend_selection_to(byte_idx)
    }

    pub fn pointer_up(&mut self) -> Vec<Effect> {
        if !self.dragging {
            return Vec::new();
        }
        self.dragging = false;
        vec![Effect::ReleasePointer(self.id)]
    }

    pub fn ensure_caret_visible_in(
        &mut self,
        caret_local: Rect,
        viewport: Size,
        padding: f64,
    ) -> Vec<Effect> {
        let next = ensure_caret_visible(caret_local, viewport, self.scroll_offset, padding);
        if (next.x - self.scroll_offset.x).abs() > 0.01 {
            self.scroll_offset.x = next.x;
            vec![
                Effect::ScrollChanged {
                    target: self.id,
                    offset_x: next.x,
                    offset_y: 0.0,
                },
                Effect::RequestRedraw,
            ]
        } else {
            Vec::new()
        }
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

    /// Mở chế độ sửa tại chỗ (sao chép giá trị đã lưu vào `TextBuffer` và bôi đen toàn bộ).
    pub fn begin_edit(&mut self, now: Timestamp) -> Vec<Effect> {
        if self.disabled || self.read_only || self.editing {
            return Vec::new();
        }
        self.editing = true;
        self.focused = true;
        let _ = self.buffer.set_text(self.committed.clone(), now);
        self.buffer.select_all();
        vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
    }

    /// Lưu bản nháp hiện tại thành giá trị chính thức và thoát chế độ sửa.
    pub fn commit(&mut self) -> Vec<Effect> {
        if !self.editing {
            return Vec::new();
        }
        self.editing = false;
        let mut next = self.buffer.text().to_string();
        if let Some(max) = self.max_length {
            next = next.chars().take(max).collect();
        }
        let changed = next != self.committed;
        self.committed = next.clone();
        let mut eff = vec![Effect::RequestRedraw];
        if changed {
            eff.push(Effect::TextChanged {
                target: self.id,
                text: next,
            });
        }
        eff
    }

    /// Hủy chỉnh sửa, hoàn tác về giá trị đã lưu trước đó.
    pub fn cancel(&mut self, now: Timestamp) -> Vec<Effect> {
        if !self.editing {
            return Vec::new();
        }
        self.editing = false;
        let _ = self.buffer.set_text(self.committed.clone(), now);
        vec![Effect::RequestRedraw]
    }

    pub fn set_focused(&mut self, focused: bool, now: Timestamp) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else if self.editing {
            if self.submit_on_blur {
                let mut eff = self.commit();
                eff.push(Effect::ClearFocus);
                eff
            } else {
                let mut eff = self.cancel(now);
                eff.push(Effect::ClearFocus);
                eff
            }
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.id) {
                    if self.editing {
                        Vec::new()
                    } else if self.read_only {
                        self.set_focused(true, now)
                    } else {
                        self.begin_edit(now)
                    }
                } else if self.focused || self.editing {
                    self.set_focused(false, now)
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                if !self.editing {
                    if matches!(key, Key::Enter | Key::Space) && !self.read_only {
                        return self.begin_edit(now);
                    }
                    return Vec::new();
                }

                match key {
                    Key::Enter => self.commit(),
                    Key::Escape => self.cancel(now),
                    Key::Backspace => self.buffer.backspace(false, now),
                    Key::Delete => self.buffer.delete(false, now),
                    Key::ArrowLeft => {
                        let word = match self.platform {
                            PlatformProfile::MacOs => modifiers.alt,
                            PlatformProfile::WindowsLinux => modifiers.ctrl,
                        };
                        self.buffer.move_left(modifiers.shift, word)
                    }
                    Key::ArrowRight => {
                        let word = match self.platform {
                            PlatformProfile::MacOs => modifiers.alt,
                            PlatformProfile::WindowsLinux => modifiers.ctrl,
                        };
                        self.buffer.move_right(modifiers.shift, word)
                    }
                    Key::Home => self.buffer.move_home(modifiers.shift),
                    Key::End => self.buffer.move_end(modifiers.shift),
                    Key::Character(ch) => {
                        let primary = match self.platform {
                            PlatformProfile::MacOs => modifiers.meta,
                            PlatformProfile::WindowsLinux => modifiers.ctrl,
                        };
                        if primary {
                            match ch.to_ascii_lowercase().as_str() {
                                "a" => {
                                    self.buffer.select_all();
                                    vec![Effect::RequestRedraw]
                                }
                                "z" if modifiers.shift => self.buffer.redo(),
                                "z" => self.buffer.undo(),
                                _ => Vec::new(),
                            }
                        } else if !modifiers.ctrl && !modifiers.alt && !modifiers.meta {
                            if let Some(max) = self.max_length
                                && self.buffer.text().chars().count() >= max
                                && self.buffer.selected_text().is_empty()
                            {
                                return Vec::new();
                            }
                            self.buffer.insert_text(ch, now)
                        } else {
                            Vec::new()
                        }
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::ImePreedit { text } if self.editing => {
                self.buffer.set_preedit(text.clone())
            }
            InputEvent::ImeCommit(text) if self.editing => {
                if let Some(max) = self.max_length {
                    let avail = max.saturating_sub(self.buffer.text().chars().count());
                    let clipped: String = text.chars().take(avail).collect();
                    self.buffer.commit_ime(&clipped, now)
                } else {
                    self.buffer.commit_ime(text, now)
                }
            }
            InputEvent::ClipboardPaste(text) if self.editing => {
                if let Some(max) = self.max_length {
                    let avail = max.saturating_sub(self.buffer.text().chars().count());
                    let clipped: String = text.chars().take(avail).collect();
                    self.buffer.insert_text(&clipped, now)
                } else {
                    self.buffer.insert_text(text, now)
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => self.pointer_up(),
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true, now),
                SemanticAction::Click => self.begin_edit(now),
                SemanticAction::SetText(text) if !self.read_only => {
                    let mut val = text.clone();
                    if let Some(max) = self.max_length {
                        val = val.chars().take(max).collect();
                    }
                    self.editing = false;
                    self.committed = val.clone();
                    let _ = self.buffer.set_text(val.clone(), now);
                    vec![
                        Effect::TextChanged {
                            target: self.id,
                            text: val,
                        },
                        Effect::RequestRedraw,
                    ]
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::TextInput` khi đang sửa, `Role::Button` khi xem).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let role = if self.editing {
            Role::TextInput
        } else {
            Role::Button
        };
        let mut node = SemanticsNode::new(self.id, role, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only);
        if self.editing {
            node = node.with_text_value(self.buffer.text().to_string());
        } else {
            node = node.with_value_text(self.committed.clone());
        }
        node
    }
}
