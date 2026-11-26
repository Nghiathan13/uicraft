//! Primitive `TagsInput` (Nhập danh sách thẻ tự do chuẩn Reka UI / Ark UI / Zag.js):
//! - Gõ chữ + `Enter` hoặc dấu phân cách (`,` / `;`) để tạo tag mới.
//! - `Backspace` khi ô rỗng sẽ tô sáng tag cuối, bấm `Backspace` lần 2 để xóa (tránh xóa nhầm!).
//! - `ArrowLeft` / `ArrowRight` điều hướng qua các tag, `Delete` xóa tag đang chọn.
//! - Hỗ trợ `allow_duplicates`, `max_tags`, `disabled`, `read_only`, `SemanticAction::SetText` & Auto-Semantics.
//!
//! Spec: Zag.js / Reka UI `TagsInput`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, Rect, Role, SemanticAction, SemanticsNode,
    TextBuffer, Timestamp,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagItem {
    pub remove_id: NodeId,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct TagsInput {
    group_id: NodeId,
    input_id: NodeId,
    next_tag_id: u64,
    tags: Vec<TagItem>,
    buffer: TextBuffer,
    highlighted_tag: Option<usize>,
    focused: bool,
    disabled: bool,
    read_only: bool,
    allow_duplicates: bool,
    max_tags: Option<usize>,
    delimiters: Vec<char>,
}

impl TagsInput {
    pub fn new(group_id: NodeId, input_id: NodeId, tag_id_base: u64) -> Self {
        Self {
            group_id,
            input_id,
            next_tag_id: tag_id_base,
            tags: Vec::new(),
            buffer: TextBuffer::new(input_id, "", false),
            highlighted_tag: None,
            focused: false,
            disabled: false,
            read_only: false,
            allow_duplicates: false,
            max_tags: None,
            delimiters: vec![',', ';'],
        }
    }

    pub fn with_initial_tags<I, S>(mut self, initial: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for raw in initial {
            let _ = self.add_tag(raw.into());
        }
        self
    }

    pub fn with_allow_duplicates(mut self, allow: bool) -> Self {
        self.allow_duplicates = allow;
        self
    }

    pub fn with_max_tags(mut self, max: usize) -> Self {
        self.max_tags = Some(max);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn with_delimiters<I: IntoIterator<Item = char>>(mut self, delimiters: I) -> Self {
        self.delimiters = delimiters.into_iter().collect();
        self
    }

    pub const fn group_id(&self) -> NodeId {
        self.group_id
    }

    pub const fn input_id(&self) -> NodeId {
        self.input_id
    }

    pub fn tags(&self) -> &[TagItem] {
        &self.tags
    }

    pub fn tag_values(&self) -> Vec<&str> {
        self.tags.iter().map(|t| t.value.as_str()).collect()
    }

    pub fn input_text(&self) -> &str {
        self.buffer.text()
    }

    pub const fn highlighted_tag(&self) -> Option<usize> {
        self.highlighted_tag
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn add_tag(&mut self, raw: impl Into<String>) -> bool {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return false;
        }
        if let Some(max) = self.max_tags
            && self.tags.len() >= max
        {
            return false;
        }
        if !self.allow_duplicates
            && self
                .tags
                .iter()
                .any(|t| t.value.eq_ignore_ascii_case(&trimmed))
        {
            return false;
        }
        let id = NodeId(self.next_tag_id);
        self.next_tag_id = self.next_tag_id.saturating_add(1);
        self.tags.push(TagItem {
            remove_id: id,
            value: trimmed,
        });
        self.highlighted_tag = None;
        true
    }

    pub fn remove_tag(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.tags.len() || self.disabled || self.read_only {
            return Vec::new();
        }
        self.tags.remove(index);
        if self.tags.is_empty() {
            self.highlighted_tag = None;
        } else if let Some(hi) = self.highlighted_tag {
            self.highlighted_tag = Some(hi.min(self.tags.len() - 1));
        }
        self.emit_changed()
    }

    fn emit_changed(&self) -> Vec<Effect> {
        let joined = self
            .tags
            .iter()
            .map(|t| t.value.as_str())
            .collect::<Vec<_>>()
            .join(",");
        vec![
            Effect::TextChanged {
                target: self.input_id,
                text: joined,
            },
            Effect::RequestRedraw,
        ]
    }

    fn commit_buffer(&mut self, now: Timestamp) -> Vec<Effect> {
        let text = self.buffer.text().to_string();
        let added = self.add_tag(text);
        let _ = self.buffer.set_text(String::new(), now);
        if added {
            self.emit_changed()
        } else {
            vec![Effect::RequestRedraw]
        }
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        self.highlighted_tag = None;
        if focused {
            vec![Effect::SetFocus(self.input_id), Effect::RequestRedraw]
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
                if let Some(tid) = *target {
                    if let Some(idx) = self.tags.iter().position(|t| t.remove_id == tid) {
                        return self.remove_tag(idx);
                    }
                    if tid == self.input_id || tid == self.group_id {
                        return self.set_focused(true);
                    }
                }
                self.set_focused(false)
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => match key {
                Key::Enter if !self.read_only => self.commit_buffer(now),
                Key::Backspace if !self.read_only => {
                    if !self.buffer.text().is_empty() {
                        self.highlighted_tag = None;
                        self.buffer.backspace(false, now)
                    } else if let Some(hi) = self.highlighted_tag {
                        self.remove_tag(hi)
                    } else if !self.tags.is_empty() {
                        self.highlighted_tag = Some(self.tags.len() - 1);
                        vec![Effect::RequestRedraw]
                    } else {
                        Vec::new()
                    }
                }
                Key::Delete if !self.read_only => {
                    if let Some(hi) = self.highlighted_tag {
                        self.remove_tag(hi)
                    } else {
                        self.buffer.delete(false, now)
                    }
                }
                Key::ArrowLeft => {
                    if self.buffer.text().is_empty() && !self.tags.is_empty() {
                        self.highlighted_tag = Some(match self.highlighted_tag {
                            None => self.tags.len() - 1,
                            Some(i) => i.saturating_sub(1),
                        });
                        vec![Effect::RequestRedraw]
                    } else {
                        self.buffer.move_left(modifiers.shift, false)
                    }
                }
                Key::ArrowRight => {
                    if let Some(hi) = self.highlighted_tag {
                        if hi + 1 < self.tags.len() {
                            self.highlighted_tag = Some(hi + 1);
                        } else {
                            self.highlighted_tag = None;
                        }
                        vec![Effect::RequestRedraw]
                    } else {
                        self.buffer.move_right(modifiers.shift, false)
                    }
                }
                Key::Escape => {
                    self.highlighted_tag = None;
                    vec![Effect::RequestRedraw]
                }
                Key::Character(ch)
                    if !self.read_only && !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
                {
                    if ch.len() == 1
                        && let Some(c) = ch.chars().next()
                        && self.delimiters.contains(&c)
                    {
                        return self.commit_buffer(now);
                    }
                    self.highlighted_tag = None;
                    self.buffer.insert_text(ch, now)
                }
                _ => Vec::new(),
            },
            InputEvent::ClipboardPaste(raw) if self.focused && !self.read_only => {
                self.highlighted_tag = None;
                let has_delim = raw
                    .chars()
                    .any(|c| self.delimiters.contains(&c) || c == '\n' || c == '\r');
                if has_delim {
                    let combined = if self.buffer.text().is_empty() {
                        raw.clone()
                    } else {
                        format!("{}{}", self.buffer.text(), raw)
                    };
                    let had_buf = !self.buffer.text().is_empty();
                    let _ = self.buffer.set_text(String::new(), now);
                    let parts: Vec<&str> = combined
                        .split(|c| self.delimiters.contains(&c) || c == '\n' || c == '\r')
                        .collect();
                    let mut any = false;
                    for part in parts {
                        if self.add_tag(part) {
                            any = true;
                        }
                    }
                    if any {
                        self.emit_changed()
                    } else if had_buf {
                        vec![Effect::RequestRedraw]
                    } else {
                        Vec::new()
                    }
                } else {
                    self.buffer.insert_text(raw, now)
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if let Some(idx) = self.tags.iter().position(|t| t.remove_id == *target)
                    && matches!(action, SemanticAction::Click)
                {
                    return self.remove_tag(idx);
                }
                if *target == self.input_id {
                    match action {
                        SemanticAction::Focus => self.set_focused(true),
                        SemanticAction::SetText(raw) if !self.read_only => {
                            let parts: Vec<&str> =
                                raw.split(|c| self.delimiters.contains(&c)).collect();
                            let mut any = false;
                            for part in parts {
                                if self.add_tag(part) {
                                    any = true;
                                }
                            }
                            if any { self.emit_changed() } else { Vec::new() }
                        }
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: `Role::Group` + `Role::TextInput` + các nút xóa tag.
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        group_bounds: Rect,
        input_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut children = Vec::with_capacity(self.tags.len() + 1);
        for t in &self.tags {
            children.push(t.remove_id);
        }
        children.push(self.input_id);

        let mut nodes = Vec::with_capacity(self.tags.len() + 2);
        nodes.push(
            SemanticsNode::new(self.group_id, Role::Group, label)
                .with_bounds(group_bounds)
                .with_disabled(self.disabled)
                .with_children(children),
        );
        for t in &self.tags {
            nodes.push(
                SemanticsNode::new(t.remove_id, Role::Button, format!("Remove {}", t.value))
                    .with_bounds(group_bounds)
                    .with_disabled(self.disabled || self.read_only),
            );
        }
        nodes.push(
            SemanticsNode::new(self.input_id, Role::TextInput, "Add tag")
                .with_bounds(input_bounds)
                .with_disabled(self.disabled)
                .with_read_only(self.read_only)
                .with_text_value(self.buffer.text().to_string()),
        );
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_input_clipboard_paste_splits_delimiters_respects_duplicates_and_max_tags() {
        let mut tags = TagsInput::new(NodeId(1), NodeId(2), 100).with_max_tags(3);
        tags.set_focused(true);

        // Dán chuỗi có dấu phân cách + trùng lặp hoa/thường + quá max_tags(3).
        let eff = tags.handle_event(
            &InputEvent::ClipboardPaste("rust, ui, RUST; wgpu, extra".into()),
            Timestamp(10),
        );
        assert_eq!(tags.tag_values(), vec!["rust", "ui", "wgpu"]);
        assert!(eff.contains(&Effect::TextChanged {
            target: NodeId(2),
            text: "rust,ui,wgpu".into(),
        }));

        // Dán chuỗi đơn không chứa delimiter -> chèn vào buffer bình thường để tiếp tục sửa.
        let mut tags2 = TagsInput::new(NodeId(1), NodeId(2), 200);
        tags2.set_focused(true);
        let _ = tags2.handle_event(&InputEvent::ClipboardPaste("draft".into()), Timestamp(20));
        assert_eq!(tags2.input_text(), "draft");
        assert!(tags2.tags().is_empty());

        // Dán phần nối tiếp có delimiter -> ghép buffer "draft" + "ed, next\nfinal".
        let _ = tags2.handle_event(
            &InputEvent::ClipboardPaste("ed, next\nfinal".into()),
            Timestamp(30),
        );
        assert_eq!(tags2.input_text(), "");
        assert_eq!(tags2.tag_values(), vec!["drafted", "next", "final"]);
    }
}
