//! Primitive `TagsInput` (Nhập danh sách thẻ tự do chuẩn Reka UI / Ark UI / Zag.js):
//! - Gõ chữ + `Enter` hoặc dấu phân cách (`,` / `;`) để tạo tag mới.
//! - `Backspace` khi ô rỗng sẽ tô sáng tag cuối, bấm `Backspace` lần 2 để xóa (tránh xóa nhầm!).
//! - `ArrowLeft` / `ArrowRight` điều hướng qua các tag, `Delete` xóa tag đang chọn.
//! - Hỗ trợ `allow_duplicates`, `max_tags`, `disabled`, `read_only`, `SemanticAction::SetText` & Auto-Semantics.
//!
//! Spec: Zag.js / Reka UI `TagsInput`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, InvalidState, Key, NodeId, PlatformProfile, Point, PointerButton,
    PressBehavior, Rect, Role, SemanticAction, SemanticsNode, TimerId, Timestamp,
};

use crate::TextInput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagItem {
    pub remove_id: NodeId,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagRejection {
    Duplicate(String),
    LimitReached(usize),
}

#[derive(Debug, Clone)]
pub struct TagsInput {
    group_id: NodeId,
    input_id: NodeId,
    next_tag_id: u64,
    tags: Vec<TagItem>,
    input: TextInput,
    highlighted_tag: Option<usize>,
    rejections: Vec<TagRejection>,
    focused: Option<NodeId>,
    press: PressBehavior,
    allow_duplicates: bool,
    max_tags: Option<usize>,
    delimiters: Vec<char>,
}

impl TagsInput {
    pub fn new(group_id: NodeId, input_id: NodeId, tag_id_base: u64) -> Self {
        let platform = if cfg!(target_os = "macos") {
            PlatformProfile::MacOs
        } else {
            PlatformProfile::WindowsLinux
        };
        Self {
            group_id,
            input_id,
            next_tag_id: tag_id_base,
            tags: Vec::new(),
            input: TextInput::single_line(input_id, "", platform),
            highlighted_tag: None,
            rejections: Vec::new(),
            focused: None,
            press: PressBehavior::new(),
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
        if disabled {
            self.set_focus_target(None);
        }
        self.input = self.input.with_disabled(disabled);
        self
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        if read_only && self.focused.is_some_and(|id| id != self.input_id) {
            self.set_focus_target(None);
        }
        self.input = self.input.with_readonly(read_only);
        self
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.input = self.input.with_blink_timer(timer, interval_ms);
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
        self.input.text()
    }

    pub fn editor(&self) -> &TextInput {
        &self.input
    }

    pub const fn is_disabled(&self) -> bool {
        self.input.is_disabled()
    }

    pub const fn is_read_only(&self) -> bool {
        self.input.is_readonly()
    }

    pub const fn highlighted_tag(&self) -> Option<usize> {
        self.highlighted_tag
    }

    pub fn rejections(&self) -> &[TagRejection] {
        &self.rejections
    }

    pub const fn is_focused(&self) -> bool {
        matches!(self.focused, Some(id) if id.0 == self.input_id.0)
    }

    pub const fn focused_id(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn is_remove_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    fn tag_index(&self, id: NodeId) -> Option<usize> {
        self.tags.iter().position(|tag| tag.remove_id == id)
    }

    pub fn add_tag(&mut self, raw: impl Into<String>) -> bool {
        self.try_add_tag(&raw.into()).unwrap_or(false)
    }

    fn try_add_tag(&mut self, raw: &str) -> Result<bool, TagRejection> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        if !self.allow_duplicates
            && self
                .tags
                .iter()
                .any(|t| t.value.eq_ignore_ascii_case(trimmed))
        {
            return Err(TagRejection::Duplicate(trimmed.to_owned()));
        }
        if let Some(max) = self.max_tags
            && self.tags.len() >= max
        {
            return Err(TagRejection::LimitReached(max));
        }
        let id = NodeId(self.next_tag_id);
        self.next_tag_id = self.next_tag_id.saturating_add(1);
        self.tags.push(TagItem {
            remove_id: id,
            value: trimmed.to_owned(),
        });
        self.highlighted_tag = None;
        Ok(true)
    }

    pub fn remove_tag(&mut self, index: usize) -> Vec<Effect> {
        if index >= self.tags.len() || self.is_disabled() || self.is_read_only() {
            return Vec::new();
        }
        let removed = self.tags.remove(index);
        self.rejections.retain(|error| match error {
            TagRejection::Duplicate(value) => !value.eq_ignore_ascii_case(&removed.value),
            TagRejection::LimitReached(limit) => self.tags.len() >= *limit,
        });
        let mut effects = self.emit_changed();
        if self.focused == Some(removed.remove_id) {
            let next = self
                .tags
                .get(index)
                .or_else(|| self.tags.last())
                .map_or(self.input_id, |tag| tag.remove_id);
            effects.extend(self.set_focus_target(Some(next)));
        } else {
            self.highlighted_tag = self.highlighted_tag.and_then(|old| {
                let index = old - usize::from(index < old);
                self.tags.len().checked_sub(1).map(|last| index.min(last))
            });
        }
        effects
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
        let draft = self.input_text().to_owned();
        self.commit_delimited(&draft, now).1
    }

    fn clear_draft(&mut self, now: Timestamp) -> Vec<Effect> {
        let mut effects = self.input.pointer_up();
        effects.extend(
            self.input
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: self.input_id,
                        action: SemanticAction::SetText(String::new()),
                    },
                    now,
                )
                .into_iter()
                .filter(|effect| !matches!(effect, Effect::TextChanged { .. })),
        );
        effects
    }

    fn is_delimiter(&self, ch: char) -> bool {
        self.delimiters.contains(&ch) || matches!(ch, '\n' | '\r')
    }

    fn commit_delimited(&mut self, text: &str, now: Timestamp) -> (bool, Vec<Effect>) {
        let parts: Vec<_> = text.split(|ch| self.is_delimiter(ch)).collect();
        let mut rejections = Vec::new();
        let mut added = false;
        for part in parts {
            match self.try_add_tag(part) {
                Ok(was_added) => added |= was_added,
                Err(rejection) if !rejections.contains(&rejection) => rejections.push(rejection),
                Err(_) => {}
            }
        }
        let mut effects = Vec::new();
        if added {
            effects.extend(self.clear_draft(now));
            effects.extend(self.emit_changed());
        }
        if self.rejections != rejections {
            self.rejections = rejections;
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        }
        (added, effects)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        self.set_focus_target(focused.then_some(self.input_id))
    }

    pub fn set_focus_target(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target.filter(|id| {
            *id == self.input_id || (!self.is_read_only() && self.tag_index(*id).is_some())
        });
        if self.is_disabled() || self.focused == target {
            return Vec::new();
        }
        self.focused = target;
        self.highlighted_tag = None;
        let mut effects = self.press.cancel();
        effects.extend(self.input.set_focused(target == Some(self.input_id)));
        if let Some(id) = target {
            effects.retain(|effect| *effect != Effect::ClearFocus);
            if id != self.input_id {
                effects.push(Effect::SetFocus(id));
            }
        } else if !effects.contains(&Effect::ClearFocus) {
            effects.push(Effect::ClearFocus);
        }
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn pointer_down_at_index(
        &mut self,
        index: usize,
        position: Point,
        now: Timestamp,
    ) -> Vec<Effect> {
        let mut effects = self.set_focused(true);
        self.highlighted_tag = None;
        effects.extend(
            self.input
                .pointer_down_at_index(index, position, false, now),
        );
        effects
    }

    pub fn pointer_move_to_index(&mut self, index: usize) -> Vec<Effect> {
        self.input.pointer_move_to_index(index)
    }

    fn complete_remove_press(&mut self, mut effects: Vec<Effect>) -> Vec<Effect> {
        let index = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => self.tag_index(*id),
            _ => None,
        });
        if let Some(index) = index {
            effects.extend(self.remove_tag(index));
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if self.is_disabled() {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if target.is_some_and(|id| self.tag_index(id).is_some()) {
                    if self.is_read_only() {
                        return Vec::new();
                    }
                    let mut effects = self.set_focus_target(*target);
                    self.press
                        .pointer_down_into(PointerButton::Primary, *target, &mut effects);
                    effects
                } else {
                    let field =
                        matches!(target, Some(id) if *id == self.input_id || *id == self.group_id);
                    let mut effects = self.set_focused(field);
                    if field {
                        effects.extend(self.set_highlighted_tag(None));
                    }
                    effects
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let effects = self.press.pointer_up(*button, *target);
                let mut effects = self.complete_remove_press(effects);
                effects.extend(self.input.handle_event(event, now));
                effects
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if !self.is_focused() => {
                if !modifiers.ctrl && !modifiers.alt && !modifiers.meta {
                    self.press.key_down(key, *repeat, self.focused)
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyUp { key } => {
                let effects = self.press.key_up(key);
                self.complete_remove_press(effects)
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                effects.extend(self.input.handle_event(event, now));
                effects
            }
            InputEvent::SemanticAction { target, action } if *target == self.input_id => {
                match action {
                    SemanticAction::Focus => self.set_focused(true),
                    SemanticAction::SetText(_) => self.handle_editor_event(event, now),
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => {
                let Some(index) = self.tag_index(*target) else {
                    return Vec::new();
                };
                if self.is_read_only() {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => self.set_focus_target(Some(*target)),
                    SemanticAction::Click => {
                        let mut effects = vec![Effect::Activated(*target)];
                        effects.extend(self.remove_tag(index));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            _ if self.is_focused() => self.handle_input_event(event, now),
            _ => Vec::new(),
        }
    }

    fn set_highlighted_tag(&mut self, index: Option<usize>) -> Vec<Effect> {
        if self.highlighted_tag == index {
            return Vec::new();
        }
        self.highlighted_tag = index;
        vec![Effect::RequestRedraw]
    }

    fn handle_input_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                if self.input.preedit().is_some() {
                    return if *key == Key::Escape {
                        self.handle_editor_event(
                            &InputEvent::ImePreedit {
                                text: String::new(),
                            },
                            now,
                        )
                    } else {
                        Vec::new()
                    };
                }
                match key {
                    Key::Enter => {
                        return if !self.is_read_only() && !repeat {
                            self.commit_buffer(now)
                        } else {
                            Vec::new()
                        };
                    }
                    Key::Backspace if !self.is_read_only() && self.input_text().is_empty() => {
                        return if *repeat {
                            Vec::new()
                        } else if let Some(index) = self.highlighted_tag {
                            self.remove_tag(index)
                        } else {
                            self.set_highlighted_tag(self.tags.len().checked_sub(1))
                        };
                    }
                    Key::Delete if !self.is_read_only() && self.highlighted_tag.is_some() => {
                        return if *repeat {
                            Vec::new()
                        } else {
                            self.remove_tag(self.highlighted_tag.unwrap())
                        };
                    }
                    Key::ArrowLeft
                        if !self.is_read_only()
                            && !modifiers.shift
                            && self.input_text().is_empty() =>
                    {
                        let next = self
                            .highlighted_tag
                            .map(|index| index.saturating_sub(1))
                            .or_else(|| self.tags.len().checked_sub(1));
                        return self.set_highlighted_tag(next);
                    }
                    Key::ArrowRight if !modifiers.shift && self.highlighted_tag.is_some() => {
                        let next = self
                            .highlighted_tag
                            .map(|index| index + 1)
                            .filter(|&index| index < self.tags.len());
                        return self.set_highlighted_tag(next);
                    }
                    Key::Escape => return self.set_highlighted_tag(None),
                    Key::Character(text)
                        if !self.is_read_only()
                            && text.chars().next().is_some_and(|ch| {
                                ch.len_utf8() == text.len() && self.delimiters.contains(&ch)
                            }) =>
                    {
                        return self.commit_buffer(now);
                    }
                    _ => {}
                }
            }
            InputEvent::ClipboardPaste(text) | InputEvent::ImeCommit(text)
                if !self.is_read_only() && text.chars().any(|ch| self.is_delimiter(ch)) =>
            {
                let cursor = self.input.cursor();
                let (start, end) = self.input.selection_range().unwrap_or((cursor, cursor));
                let mut combined = self.input_text().to_owned();
                combined.replace_range(start..end, text);
                let (added, mut effects) = self.commit_delimited(&combined, now);
                if !added && matches!(event, InputEvent::ImeCommit(_)) {
                    effects.extend(self.input.handle_event(
                        &InputEvent::ImePreedit {
                            text: String::new(),
                        },
                        now,
                    ));
                }
                return effects;
            }
            _ => {}
        }
        self.handle_editor_event(event, now)
    }

    fn handle_editor_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        let effects = self.input.handle_event(event, now);
        if matches!(event, InputEvent::ImePreedit { .. })
            || effects
                .iter()
                .any(|effect| matches!(effect, Effect::TextChanged { .. }))
        {
            self.highlighted_tag = None;
            self.rejections.clear();
        }
        effects
    }

    pub fn group_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.group_id, Role::Group, label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_children(
                self.tags
                    .iter()
                    .map(|tag| tag.remove_id)
                    .chain([self.input_id]),
            )
    }

    pub fn input_semantics(&self, bounds: Rect) -> SemanticsNode {
        let node = self.input.semantics_node("Add tag", bounds);
        if !self.rejections.is_empty() && !self.input_text().trim().is_empty() {
            node.with_invalid(InvalidState::True)
        } else {
            node
        }
    }

    pub fn remove_semantics(&self, tag: &TagItem, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(tag.remove_id, Role::Button, format!("Remove {}", tag.value))
            .with_bounds(bounds)
            .with_disabled(self.is_disabled() || self.is_read_only())
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: `Role::Group` + `Role::TextInput` + các nút xóa tag.
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        group_bounds: Rect,
        input_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.tags.len() + 2);
        nodes.push(self.group_semantics(label, group_bounds));
        nodes.extend(
            self.tags
                .iter()
                .map(|tag| self.remove_semantics(tag, group_bounds)),
        );
        nodes.push(self.input_semantics(input_bounds));
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn tags_input_remove_buttons_cancel_and_recover_focus() {
        let input = NodeId(2);
        let mut tags = TagsInput::new(NodeId(1), input, 100).with_initial_tags(["one", "two"]);
        let first = tags.tags()[0].remove_id;
        let second = tags.tags()[1].remove_id;
        let now = Timestamp(10);
        let down = InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(first),
        };
        let up = |target| InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target,
        };

        tags.handle_event(&down, now);
        assert!(tags.is_remove_pressed(first));
        assert_eq!(tags.tag_values(), ["one", "two"]);
        assert!(
            !tags
                .handle_event(&up(Some(second)), now)
                .contains(&Effect::Activated(first))
        );
        assert!(!tags.is_remove_pressed(first));
        assert_eq!(tags.tag_values(), ["one", "two"]);

        tags.handle_event(&down, now);
        let effects = tags.handle_event(&up(Some(first)), now);
        assert!(effects.contains(&Effect::Activated(first)));
        assert!(effects.contains(&Effect::SetFocus(second)));
        assert_eq!(tags.focused_id(), Some(second));
        assert_eq!(tags.tag_values(), ["two"]);

        tags.handle_event(
            &InputEvent::KeyDown {
                key: Key::Space,
                modifiers: Modifiers::default(),
                repeat: false,
            },
            now,
        );
        tags.handle_event(&InputEvent::KeyUp { key: Key::Enter }, now);
        assert_eq!(tags.tag_values(), ["two"]);
        let effects = tags.handle_event(&InputEvent::KeyUp { key: Key::Space }, now);
        assert!(effects.contains(&Effect::SetFocus(input)));
        assert_eq!(tags.focused_id(), Some(input));
        assert!(tags.tags().is_empty());
    }

    #[test]
    fn tags_input_rejects_duplicates_and_clears_rejected_ime_preedit() {
        let input = NodeId(2);
        let mut tags = TagsInput::new(NodeId(1), input, 100)
            .with_initial_tags(["rust"])
            .with_max_tags(2);
        let now = Timestamp(10);
        tags.set_focused(true);
        tags.handle_event(&InputEvent::ClipboardPaste("RUST".into()), now);
        tags.handle_event(
            &InputEvent::KeyDown {
                key: Key::Enter,
                modifiers: Modifiers::default(),
                repeat: false,
            },
            now,
        );
        assert_eq!(tags.tag_values(), ["rust"]);
        assert_eq!(tags.input_text(), "RUST");
        assert_eq!(tags.rejections(), [TagRejection::Duplicate("RUST".into())]);

        tags = tags.with_max_tags(1);
        tags.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("a".into()),
                modifiers: Modifiers {
                    ctrl: !cfg!(target_os = "macos"),
                    meta: cfg!(target_os = "macos"),
                    ..Default::default()
                },
                repeat: false,
            },
            now,
        );
        tags.handle_event(&InputEvent::ClipboardPaste("draft".into()), now);
        tags.handle_event(&InputEvent::ImePreedit { text: "ed".into() }, now);
        assert_eq!(tags.editor().preedit(), Some("ed"));
        tags.handle_event(&InputEvent::ImeCommit("ed,new".into()), now);
        assert_eq!(tags.tag_values(), ["rust"]);
        assert_eq!(tags.input_text(), "draft");
        assert_eq!(tags.editor().preedit(), None);
        assert_eq!(tags.rejections(), [TagRejection::LimitReached(1)]);
    }

    #[test]
    fn tags_input_treats_set_text_as_a_draft_and_protects_tags_during_ime_or_repeat() {
        let input = NodeId(2);
        let mut tags = TagsInput::new(NodeId(1), input, 100).with_initial_tags(["one", "two"]);
        let now = Timestamp(10);
        let key = |key, repeat| InputEvent::KeyDown {
            key,
            repeat,
            modifiers: Modifiers::default(),
        };
        tags.set_focused(true);
        tags.handle_event(&InputEvent::ImePreedit { text: "đ".into() }, now);
        for pressed in [
            Key::Backspace,
            Key::Delete,
            Key::ArrowLeft,
            Key::Enter,
            Key::Character(",".into()),
        ] {
            tags.handle_event(&key(pressed, false), now);
            assert_eq!(tags.tag_values(), ["one", "two"]);
            assert_eq!(tags.highlighted_tag(), None);
            assert_eq!(tags.editor().preedit(), Some("đ"));
        }
        tags.handle_event(&key(Key::Escape, false), now);
        assert_eq!(tags.editor().preedit(), None);

        tags.handle_event(&key(Key::Backspace, false), now);
        assert_eq!(tags.highlighted_tag(), Some(1));
        for pressed in [Key::Backspace, Key::Delete] {
            tags.handle_event(&key(pressed, true), now);
            assert_eq!(tags.tag_values(), ["one", "two"]);
        }
        tags.handle_event(&key(Key::Backspace, false), now);
        assert_eq!(tags.tag_values(), ["one"]);

        tags.handle_event(
            &InputEvent::SemanticAction {
                target: input,
                action: SemanticAction::SetText("ba,bốn".into()),
            },
            now,
        );
        assert_eq!(tags.tag_values(), ["one"]);
        assert_eq!(tags.highlighted_tag(), None);
        assert_eq!(tags.input_text(), "ba,bốn");
        tags.handle_event(&key(Key::Enter, false), now);
        assert_eq!(tags.tag_values(), ["one", "ba", "bốn"]);
        assert_eq!(tags.input_text(), "");
    }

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
