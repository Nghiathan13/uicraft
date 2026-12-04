//! Primitive `Combobox`: Ô nhập lọc danh sách realtime ghép `Disclosure`, `PopupPlacement`,
//! `SelectionModel` và `PressBehavior` — hỗ trợ cả **Single-select** lẫn **Multi-select (Tags/Chips)**!
//!
//! Spec: W3C WAI-ARIA APG Combobox Pattern
//!
//! - Gõ ký tự tự động mở danh sách và lọc mục khớp; `↑/↓` duyệt mục đã lọc; `Enter`/Click chọn.
//! - Chế độ **Multi-select (`new_multi` / `with_multi_select(true)`)**:
//!   - Chọn mục sẽ bật/tắt chip trong danh sách `selected_ids()`, tự xóa `query`, và giữ popup mở để chọn liên tiếp.
//!   - Nhấn `Backspace` khi `query` đang rỗng sẽ xóa chip cuối cùng (chuẩn Linear/GitHub/Radix).
//! - `Esc` lần 1 đóng popup, `Esc` lần 2 xóa từ khóa lọc.
//! - Xuất đầy đủ `SemanticsNode` chuẩn WAI-ARIA 1.2 (`ComboBox` + `Listbox` + `ListboxOption`).

use std::borrow::Cow;

use uicraft_behaviors::{
    CaretBlink, Disclosure, Effect, InputEvent, Key, NodeId, Orientation, PointerButton,
    PopupOptions, PopupPosition, PressBehavior, Rect, Role, SelectionMode, SelectionModel,
    SemanticAction, SemanticsNode, Size, TimerId, compute_popup_position,
};

fn strip_newlines(text: &str) -> String {
    text.chars()
        .filter(|&ch| ch != '\r' && ch != '\n')
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboboxItem {
    pub id: NodeId,
    pub label: String,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Combobox {
    input_id: NodeId,
    popup_id: NodeId,
    items: Vec<ComboboxItem>,
    query: String,
    input_focused: bool,
    caret: CaretBlink,
    disabled: bool,
    highlighted: Option<NodeId>,
    multi_select: bool,
    /// Danh sách thứ tự các chip đã chọn (dùng cho Multi-select Tags/Chips).
    selected_tags: Vec<NodeId>,
    disclosure: Disclosure,
    selection: SelectionModel,
    press: PressBehavior,
    popup_options: PopupOptions,
}

impl Combobox {
    pub fn new(input_id: NodeId, popup_id: NodeId, items: Vec<ComboboxItem>) -> Self {
        Self {
            input_id,
            popup_id,
            items,
            query: String::new(),
            input_focused: false,
            caret: CaretBlink::default(),
            disabled: false,
            highlighted: None,
            multi_select: false,
            selected_tags: Vec::new(),
            disclosure: Disclosure::new(popup_id, false),
            selection: SelectionModel::new(SelectionMode::Single, true),
            press: PressBehavior::new(),
            popup_options: PopupOptions::default(),
        }
    }

    /// Khởi tạo `Combobox` ở chế độ **Multi-select (Tags/Chips)**.
    pub fn new_multi(input_id: NodeId, popup_id: NodeId, items: Vec<ComboboxItem>) -> Self {
        Self {
            multi_select: true,
            selection: SelectionModel::new(SelectionMode::Multiple, true),
            ..Self::new(input_id, popup_id, items)
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            let _ = self.set_input_focused(false);
        }
        self.disabled = disabled;
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            self.set_input_focused(false)
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub const fn popup_options(&self) -> PopupOptions {
        self.popup_options
    }

    pub const fn input_id(&self) -> NodeId {
        self.input_id
    }

    pub const fn popup_id(&self) -> NodeId {
        self.popup_id
    }

    pub const fn is_multi_select(&self) -> bool {
        self.multi_select
    }

    pub fn items(&self) -> &[ComboboxItem] {
        &self.items
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.caret = self.caret.with_timer(timer, interval_ms);
        self
    }

    pub fn is_caret_visible(&self) -> bool {
        self.input_focused && self.caret.is_visible()
    }

    fn restart_caret(&mut self, effects: &mut Vec<Effect>) {
        if self.input_focused {
            self.caret.restart(effects);
        }
    }

    pub fn is_input_focused(&self) -> bool {
        self.input_focused
    }

    pub fn is_option_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.input_id || id == self.popup_id || self.items.iter().any(|i| i.id == id)
    }

    pub fn set_input_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        if focused {
            if self.input_focused {
                return Vec::new();
            }
            self.input_focused = true;
            let mut effects = vec![Effect::SetFocus(self.input_id), Effect::RequestRedraw];
            self.caret.restart(&mut effects);
            effects
        } else {
            let was_focused = self.input_focused;
            self.input_focused = false;
            let had_highlight = self.highlighted.take().is_some();
            let mut effects = self.press.cancel();
            effects.extend(self.disclosure.close());
            if was_focused {
                self.caret.stop(&mut effects);
                effects.push(Effect::ClearFocus);
            }
            if (was_focused || had_highlight || !effects.is_empty())
                && !effects.contains(&Effect::RequestRedraw)
            {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    pub fn open(&mut self) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let mut effects = self.disclosure.open();
        let highlight_valid = self.highlighted.is_some_and(|id| {
            self.filtered_items()
                .into_iter()
                .any(|item| item.id == id && !item.disabled)
        });
        if !highlight_valid {
            let next = self.first_enabled_filtered();
            if self.highlighted != next {
                self.highlighted = next;
                if !effects.contains(&Effect::RequestRedraw) {
                    effects.push(Effect::RequestRedraw);
                }
            }
        }
        effects
    }

    pub fn close(&mut self) -> Vec<Effect> {
        let mut effects = self.press.cancel();
        let had_highlight = self.highlighted.take().is_some();
        effects.extend(self.disclosure.close());
        if had_highlight && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_query(&mut self, query: impl Into<String>) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let clean = strip_newlines(&query.into());
        if self.query == clean {
            return Vec::new();
        }
        self.query = clean;
        let mut effects = if self.is_open() || !self.query.is_empty() {
            self.disclosure.open()
        } else {
            Vec::new()
        };
        self.highlighted = if self.is_open() {
            self.first_enabled_filtered()
        } else {
            None
        };
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        self.restart_caret(&mut effects);
        effects
    }

    pub fn highlighted(&self) -> Option<NodeId> {
        self.highlighted
    }

    pub fn selected(&self) -> Option<NodeId> {
        if self.multi_select {
            self.selected_tags.first().copied()
        } else {
            self.selection.first_selected()
        }
    }

    /// Toàn bộ `NodeId` các chip đang được chọn theo đúng thứ tự chọn (dùng cho Multi-select Tags/Chips).
    pub fn selected_ids(&self) -> Vec<NodeId> {
        if self.multi_select {
            self.selected_tags.clone()
        } else {
            self.selection.first_selected().into_iter().collect()
        }
    }

    /// Danh sách `&ComboboxItem` tương ứng các chip đang chọn.
    pub fn selected_items(&self) -> Vec<&ComboboxItem> {
        self.selected_ids()
            .into_iter()
            .filter_map(|id| self.items.iter().find(|i| i.id == id))
            .collect()
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        if self.multi_select {
            self.selected_tags.contains(&id)
        } else {
            self.selection.is_selected(id)
        }
    }

    /// Gỡ bỏ 1 chip cụ thể (vd bấm nút `×` trên tag).
    pub fn remove_tag(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.multi_select {
            return Vec::new();
        }
        let Some(pos) = self.selected_tags.iter().position(|&x| x == id) else {
            return Vec::new();
        };
        self.selected_tags.remove(pos);
        let _ = self.selection.toggle(id);
        vec![
            Effect::SelectionChanged(self.selected_tags.clone()),
            Effect::RequestRedraw,
        ]
    }

    /// Xóa toàn bộ chip đã chọn.
    pub fn clear_tags(&mut self) -> Vec<Effect> {
        if self.selected_tags.is_empty() {
            return Vec::new();
        }
        self.selected_tags.clear();
        self.selection = SelectionModel::new(
            if self.multi_select {
                SelectionMode::Multiple
            } else {
                SelectionMode::Single
            },
            true,
        );
        vec![Effect::SelectionChanged(Vec::new()), Effect::RequestRedraw]
    }

    /// Trả các mục khớp với từ khóa `query` (không phân biệt hoa/thường).
    pub fn filtered_items(&self) -> Vec<&ComboboxItem> {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return self.items.iter().collect();
        }
        self.items
            .iter()
            .filter(|item| item.label.to_lowercase().contains(&q))
            .collect()
    }

    pub fn compute_popup_rect(
        &self,
        input_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(input_rect, popup_size, viewport, self.popup_options)
    }

    fn first_enabled_filtered(&self) -> Option<NodeId> {
        self.filtered_items()
            .into_iter()
            .find(|i| !i.disabled)
            .map(|i| i.id)
    }

    fn move_highlight(&mut self, delta: isize) -> Vec<Effect> {
        let enabled: Vec<NodeId> = self
            .filtered_items()
            .into_iter()
            .filter(|i| !i.disabled)
            .map(|i| i.id)
            .collect();
        if enabled.is_empty() {
            self.highlighted = None;
            return Vec::new();
        }

        let next = match self
            .highlighted
            .and_then(|cur| enabled.iter().position(|&id| id == cur))
        {
            Some(idx) => {
                let n = enabled.len() as isize;
                enabled[(idx as isize + delta).rem_euclid(n) as usize]
            }
            None if delta >= 0 => enabled[0],
            None => *enabled.last().unwrap(),
        };
        self.highlighted = Some(next);
        vec![Effect::RequestRedraw]
    }

    fn append_query(&mut self, text: &str) -> Vec<Effect> {
        let clean = strip_newlines(text);
        if clean.is_empty() {
            return Vec::new();
        }
        self.query.push_str(&clean);
        let mut effects = self.disclosure.open();
        self.highlighted = self.first_enabled_filtered();
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        self.restart_caret(&mut effects);
        effects
    }

    fn focus_and_open(&mut self) -> Vec<Effect> {
        self.input_focused = true;
        let mut effects = vec![Effect::SetFocus(self.input_id)];
        effects.extend(self.disclosure.open());
        self.highlighted = self.first_enabled_filtered();
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        self.restart_caret(&mut effects);
        effects
    }

    fn select_item(&mut self, id: NodeId) -> Vec<Effect> {
        let Some(label) = self
            .items
            .iter()
            .find(|i| i.id == id && !i.disabled)
            .map(|i| i.label.clone())
        else {
            return Vec::new();
        };

        if self.multi_select {
            if let Some(pos) = self.selected_tags.iter().position(|&x| x == id) {
                self.selected_tags.remove(pos);
            } else {
                self.selected_tags.push(id);
            }
            let _ = self.selection.toggle(id);
            self.query.clear();
            self.highlighted = self.first_enabled_filtered();
            let mut effects = vec![
                Effect::SelectionChanged(self.selected_tags.clone()),
                Effect::RequestRedraw,
            ];
            self.restart_caret(&mut effects);
            return effects;
        }

        self.query = label;
        self.highlighted = None;
        let mut effects = self.selection.select(id);
        effects.extend(self.disclosure.close());
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        self.restart_caret(&mut effects);
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if matches!(
            event,
            InputEvent::TimerFired(_) | InputEvent::WindowFocused(true)
        ) {
            return self.caret.handle_event(event, self.input_focused);
        }
        if self.disabled {
            if matches!(event, InputEvent::WindowFocused(false)) {
                let mut effects = self.caret.handle_event(event, false);
                effects.extend(self.press.cancel());
                effects.extend(self.disclosure.close());
                return effects;
            }
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.input_id) {
                    self.focus_and_open()
                } else if self.is_open()
                    && let Some(id) = *target
                {
                    if self.items.iter().any(|i| i.id == id && !i.disabled) {
                        self.highlighted = Some(id);
                        self.press.pointer_down(*button, Some(id))
                    } else if id == self.popup_id || self.items.iter().any(|i| i.id == id) {
                        Vec::new()
                    } else {
                        self.set_input_focused(false)
                    }
                } else {
                    self.set_input_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if self.is_open()
                    && let Some(id) = *target
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.select_item(id));
                }
                effects
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.input_focused => match key {
                Key::ArrowDown if modifiers.alt && !modifiers.ctrl && !modifiers.meta => {
                    self.open()
                }
                Key::ArrowUp if modifiers.alt && !modifiers.ctrl && !modifiers.meta => self.close(),
                _ if modifiers.ctrl || modifiers.alt || modifiers.meta => Vec::new(),
                Key::ArrowDown => {
                    let mut effects = self.disclosure.open();
                    effects.extend(self.move_highlight(1));
                    effects
                }
                Key::ArrowUp => {
                    let mut effects = self.disclosure.open();
                    effects.extend(self.move_highlight(-1));
                    effects
                }
                Key::Enter => {
                    if self.is_open()
                        && let Some(id) = self.highlighted
                    {
                        self.select_item(id)
                    } else {
                        Vec::new()
                    }
                }
                Key::Escape => {
                    if self.is_open() {
                        self.close()
                    } else if !self.query.is_empty() {
                        self.query.clear();
                        let mut effects = vec![Effect::RequestRedraw];
                        self.restart_caret(&mut effects);
                        effects
                    } else {
                        Vec::new()
                    }
                }
                Key::Backspace => {
                    if self.query.is_empty() && self.multi_select {
                        // Backspace khi ô tìm kiếm rỗng -> xóa chip cuối cùng!
                        if let Some(last_id) = self.selected_tags.last().copied() {
                            return self.remove_tag(last_id);
                        }
                        return Vec::new();
                    }
                    if self.query.pop().is_some() {
                        let mut effects = self.disclosure.open();
                        self.highlighted = self.first_enabled_filtered();
                        if !effects.contains(&Effect::RequestRedraw) {
                            effects.push(Effect::RequestRedraw);
                        }
                        self.restart_caret(&mut effects);
                        effects
                    } else {
                        Vec::new()
                    }
                }
                Key::Space => self.append_query(" "),
                Key::Character(text) => self.append_query(text),
                _ => Vec::new(),
            },
            InputEvent::ImeCommit(text) | InputEvent::ClipboardPaste(text)
                if self.input_focused =>
            {
                self.append_query(text)
            }
            InputEvent::SemanticAction { target, action } => {
                if *target == self.input_id {
                    match action {
                        SemanticAction::Focus => self.set_input_focused(true),
                        SemanticAction::Click => self.focus_and_open(),
                        SemanticAction::SetText(text) => {
                            self.input_focused = true;
                            self.query = strip_newlines(text);
                            let mut effects = vec![Effect::SetFocus(self.input_id)];
                            effects.extend(self.disclosure.open());
                            self.highlighted = self.first_enabled_filtered();
                            if !effects.contains(&Effect::RequestRedraw) {
                                effects.push(Effect::RequestRedraw);
                            }
                            self.restart_caret(&mut effects);
                            effects
                        }
                        _ => Vec::new(),
                    }
                } else if self.is_open()
                    && matches!(action, SemanticAction::Click)
                    && self.items.iter().any(|i| i.id == *target && !i.disabled)
                {
                    self.select_item(*target)
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.caret.handle_event(event, self.input_focused);
                effects.extend(self.press.cancel());
                effects.extend(self.disclosure.close());
                effects
            }
            _ => Vec::new(),
        }
    }

    pub fn input_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        placeholder: impl Into<String>,
        bounds: Rect,
    ) -> SemanticsNode {
        let placeholder = placeholder.into();
        let mut input = SemanticsNode::new(self.input_id, Role::ComboBox, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_expanded(self.is_open())
            .with_text_value(self.query.clone());
        if !placeholder.is_empty() {
            input = input.with_placeholder(placeholder);
        }
        if self.is_open() {
            input = input.with_controls([self.popup_id]);
            if let Some(active) = self.highlighted
                && self
                    .filtered_items()
                    .into_iter()
                    .any(|i| i.id == active && !i.disabled)
            {
                input = input.with_active_descendant(active);
            }
        }
        input
    }

    pub fn popup_semantics(
        &self,
        popup_label: impl Into<Cow<'static, str>>,
        popup_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        if !self.is_open() {
            return Vec::new();
        }
        let visible = self.filtered_items();
        let len = visible.len();
        let mut nodes = Vec::with_capacity(len + 1);
        nodes.push(
            SemanticsNode::new(self.popup_id, Role::Listbox, popup_label)
                .with_bounds(popup_bounds)
                .with_orientation(Orientation::Vertical)
                .with_multiselectable(self.multi_select)
                .with_children(visible.iter().map(|i| i.id))
                .with_set_size(len),
        );
        for (idx, item) in visible.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(item.id, Role::ListboxOption, item.label.clone())
                    .with_bounds(item_bounds(item.id))
                    .with_disabled(item.disabled)
                    .with_selected(self.is_selected(item.id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::ComboBox` + khi mở thêm `Role::Listbox` & `Role::ListboxOption`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        input_bounds: Rect,
        popup_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = self.popup_semantics("Suggestions", popup_bounds, item_bounds);
        nodes.insert(0, self.input_semantics(label, "", input_bounds));
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point, SemanticsTree, audit_semantics_tree};

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    fn audit_combo(cb: &Combobox, label: &str, placeholder: &str) -> SemanticsTree {
        let input_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 240.0,
            height: 32.0,
        };
        let popup_rect = Rect {
            x: 0.0,
            y: 38.0,
            width: 240.0,
            height: 120.0,
        };
        let input = cb.input_semantics(label.to_owned(), placeholder, input_rect);
        let popup = cb.popup_semantics("Suggestions", popup_rect, |_| Rect {
            x: 4.0,
            y: 42.0,
            width: 232.0,
            height: 32.0,
        });
        let mut root_children = vec![cb.input_id()];
        if let Some(list) = popup.first() {
            root_children.push(list.id);
        }
        let mut tree = SemanticsTree::new(NodeId(99_000))
            .with_focus(cb.is_input_focused().then_some(cb.input_id()));
        tree.push(
            SemanticsNode::new(NodeId(99_000), Role::Window, "Combobox Test")
                .with_children(root_children),
        );
        tree.push(input);
        for node in popup {
            tree.push(node);
        }
        let violations = audit_semantics_tree(&tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        tree
    }

    #[test]
    fn combobox_filters_realtime_and_selects_with_enter() {
        let mut cb = Combobox::new(
            NodeId(1),
            NodeId(2),
            vec![
                ComboboxItem {
                    id: NodeId(10),
                    label: "Rust".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(11),
                    label: "TypeScript".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(12),
                    label: "Ruby".into(),
                    disabled: false,
                },
            ],
        );

        // Focus vào ô nhập.
        cb.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });

        // Gõ "ru" -> lọc còn Rust & Ruby, tự highlight Rust.
        for ch in ["r", "u"] {
            cb.handle_event(&InputEvent::KeyDown {
                key: Key::Character(ch.into()),
                repeat: false,
                modifiers: Modifiers::default(),
            });
        }
        assert!(cb.is_open());
        assert_eq!(cb.filtered_items().len(), 2);
        assert_eq!(cb.highlighted(), Some(NodeId(10)));

        // ArrowDown sang Ruby -> Enter chọn Ruby và đóng popup.
        cb.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        cb.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(cb.selected(), Some(NodeId(12)));
        assert_eq!(cb.query(), "Ruby");
        assert!(!cb.is_open());
    }

    #[test]
    fn space_ime_paste_alt_arrows_and_modifier_chord_guard() {
        let mut cb = Combobox::new(
            NodeId(1),
            NodeId(2),
            vec![
                ComboboxItem {
                    id: NodeId(10),
                    label: "Alpha Beta".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(11),
                    label: "Gamma Delta".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(12),
                    label: "Tiếng Việt".into(),
                    disabled: false,
                },
            ],
        )
        .with_popup_options(PopupOptions::default().with_offset(8.0));

        assert_eq!(cb.items().len(), 3);
        assert!(cb.contains(NodeId(1)));
        assert!(cb.contains(NodeId(2)));
        assert!(cb.contains(NodeId(11)));
        assert!(!cb.contains(NodeId(99)));

        // Focus via set_input_focused keeps popup closed until Alt+ArrowDown or typing.
        let focus_eff = cb.set_input_focused(true);
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(cb.is_input_focused());
        assert!(!cb.is_open());

        // Alt+ArrowDown opens popup; Alt+ArrowUp closes popup without losing input focus.
        cb.handle_event(&key_down(
            Key::ArrowDown,
            Modifiers {
                alt: true,
                ..Default::default()
            },
        ));
        assert!(cb.is_open());
        assert_eq!(cb.highlighted(), Some(NodeId(10)));
        cb.handle_event(&key_down(
            Key::ArrowUp,
            Modifiers {
                alt: true,
                ..Default::default()
            },
        ));
        assert!(!cb.is_open());
        assert!(cb.is_input_focused());

        // Ctrl+A / Ctrl+C / Meta+K must NOT append stray letters to query.
        for (ctrl, meta, key) in [
            (true, false, Key::Character("a".into())),
            (true, false, Key::Character("c".into())),
            (false, true, Key::Character("k".into())),
            (true, false, Key::Space),
        ] {
            let eff = cb.handle_event(&key_down(
                key,
                Modifiers {
                    ctrl,
                    meta,
                    ..Default::default()
                },
            ));
            assert!(eff.is_empty());
        }
        assert_eq!(cb.query(), "");
        assert!(!cb.is_open());

        // Typing with Key::Space updates query and filters.
        cb.handle_event(&key_down(Key::Character("a".into()), Modifiers::default()));
        cb.handle_event(&key_down(Key::Space, Modifiers::default()));
        cb.handle_event(&key_down(Key::Character("b".into()), Modifiers::default()));
        assert_eq!(cb.query(), "a b");
        assert!(cb.is_open());
        assert_eq!(cb.filtered_items().len(), 1);
        assert_eq!(cb.highlighted(), Some(NodeId(10)));

        // Escape 1 closes popup keeping focus; Escape 2 clears query.
        cb.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!cb.is_open());
        assert!(cb.is_input_focused());
        assert_eq!(cb.query(), "a b");
        cb.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert_eq!(cb.query(), "");
        assert!(cb.is_input_focused());

        // ClipboardPaste strips \r\n, opens, and filters.
        cb.handle_event(&InputEvent::ClipboardPaste("Gamma\r\n".into()));
        assert_eq!(cb.query(), "Gamma");
        assert!(cb.is_open());
        assert_eq!(cb.highlighted(), Some(NodeId(11)));

        // Clear via set_query(""), then ImeCommit filters Unicode.
        cb.set_query("");
        cb.handle_event(&InputEvent::ImeCommit("Việt\n".into()));
        assert_eq!(cb.query(), "Việt");
        assert!(cb.is_open());
        assert_eq!(cb.highlighted(), Some(NodeId(12)));
    }

    #[test]
    fn disabled_option_click_keeps_popup_open_and_arrows_skip_disabled() {
        let mut cb = Combobox::new(
            NodeId(1),
            NodeId(2),
            vec![
                ComboboxItem {
                    id: NodeId(10),
                    label: "First".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(11),
                    label: "Disabled".into(),
                    disabled: true,
                },
                ComboboxItem {
                    id: NodeId(12),
                    label: "Last".into(),
                    disabled: false,
                },
            ],
        );

        cb.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(cb.is_open());
        assert_eq!(cb.highlighted(), Some(NodeId(10)));

        // ArrowDown skips disabled NodeId(11) -> NodeId(12), then wraps to NodeId(10).
        cb.handle_event(&key_down(Key::ArrowDown, Modifiers::default()));
        assert_eq!(cb.highlighted(), Some(NodeId(12)));
        cb.handle_event(&key_down(Key::ArrowDown, Modifiers::default()));
        assert_eq!(cb.highlighted(), Some(NodeId(10)));
        cb.handle_event(&key_down(Key::ArrowUp, Modifiers::default()));
        assert_eq!(cb.highlighted(), Some(NodeId(12)));

        // Clicking disabled NodeId(11) keeps popup open & input focused!
        let down = cb.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        let up = cb.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(down.is_empty());
        assert!(up.is_empty());
        assert!(cb.is_open());
        assert!(cb.is_input_focused());
        assert_eq!(cb.selected(), None);

        // PointerDown on enabled option marks pressed until PointerUp; drag-off cancels.
        cb.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(10)),
        });
        assert!(cb.is_option_pressed(NodeId(10)));
        cb.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(2)),
        });
        assert!(!cb.is_option_pressed(NodeId(10)));
        assert_eq!(cb.selected(), None);
        assert!(cb.is_open());
    }

    #[test]
    fn multi_select_tags_backspace_remove_tag_and_escape() {
        let mut cb = Combobox::new_multi(
            NodeId(1),
            NodeId(2),
            vec![
                ComboboxItem {
                    id: NodeId(10),
                    label: "RovingFocus".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(11),
                    label: "SafePolygon".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(12),
                    label: "FocusVisible".into(),
                    disabled: false,
                },
            ],
        );

        cb.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(cb.is_open());
        assert!(cb.is_input_focused());

        // Select RovingFocus & SafePolygon via Enter.
        cb.handle_event(&key_down(Key::Enter, Modifiers::default()));
        cb.handle_event(&key_down(Key::ArrowDown, Modifiers::default()));
        cb.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert_eq!(cb.selected_ids(), vec![NodeId(10), NodeId(11)]);
        assert!(cb.is_open());
        assert_eq!(cb.query(), "");

        // Toggling already-selected RovingFocus removes it.
        cb.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert_eq!(cb.selected_ids(), vec![NodeId(11)]);
        // Re-add RovingFocus.
        cb.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert_eq!(cb.selected_ids(), vec![NodeId(11), NodeId(10)]);

        // remove_tag emits single SelectionChanged + RequestRedraw (no duplicates).
        let eff = cb.remove_tag(NodeId(11));
        assert_eq!(
            eff,
            vec![
                Effect::SelectionChanged(vec![NodeId(10)]),
                Effect::RequestRedraw,
            ]
        );
        assert_eq!(cb.selected_ids(), vec![NodeId(10)]);

        // Backspace on empty query removes last selected tag.
        let bs_eff = cb.handle_event(&key_down(Key::Backspace, Modifiers::default()));
        assert_eq!(
            bs_eff,
            vec![Effect::SelectionChanged(Vec::new()), Effect::RequestRedraw]
        );
        assert!(cb.selected_ids().is_empty());

        // Escape 1 closes popup, Escape 2 clears non-empty query.
        cb.handle_event(&key_down(Key::Character("f".into()), Modifiers::default()));
        assert!(cb.is_open());
        assert_eq!(cb.query(), "f");
        cb.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!cb.is_open());
        assert_eq!(cb.query(), "f");
        cb.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert_eq!(cb.query(), "");
    }

    #[test]
    fn disabled_and_semantic_actions_and_semantics_audit() {
        let mut cb = Combobox::new_multi(
            NodeId(1),
            NodeId(2),
            vec![
                ComboboxItem {
                    id: NodeId(10),
                    label: "One".into(),
                    disabled: false,
                },
                ComboboxItem {
                    id: NodeId(11),
                    label: "Two".into(),
                    disabled: true,
                },
            ],
        );

        // Closed audit.
        let closed = audit_combo(&cb, "Items", "Filter...");
        let closed_input = closed.find(NodeId(1)).unwrap();
        assert_eq!(closed_input.role, Role::ComboBox);
        assert_eq!(closed_input.expanded, Some(false));
        assert!(closed_input.controls.is_empty());
        assert_eq!(closed_input.active_descendant, None);
        assert_eq!(closed_input.placeholder.as_deref(), Some("Filter..."));
        assert!(closed.find(NodeId(2)).is_none());

        // SemanticAction::Focus focuses without opening; SetText focuses, updates query, opens.
        cb.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Focus,
        });
        assert!(cb.is_input_focused());
        assert!(!cb.is_open());

        cb.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::SetText("on".into()),
        });
        assert!(cb.is_open());
        assert_eq!(cb.query(), "on");
        assert_eq!(cb.highlighted(), Some(NodeId(10)));

        let filtered = audit_combo(&cb, "Items", "Filter...");
        assert_eq!(
            filtered.find(NodeId(1)).unwrap().active_descendant,
            Some(NodeId(10))
        );
        let list = filtered.find(NodeId(2)).unwrap();
        assert_eq!(list.role, Role::Listbox);
        assert_eq!(list.orientation, Some(Orientation::Vertical));
        assert!(list.multiselectable);
        assert_eq!(list.set_size, Some(1));

        // SemanticAction::Click on enabled option selects; empty filter passes audit too.
        cb.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::Click,
        });
        assert_eq!(cb.selected_ids(), vec![NodeId(10)]);
        assert_eq!(cb.query(), "");

        let open_all = audit_combo(&cb, "Items", "Filter...");
        assert_eq!(open_all.find(NodeId(2)).unwrap().set_size, Some(2));
        assert!(open_all.find(NodeId(11)).unwrap().disabled);

        cb.set_query("zzz");
        let empty = audit_combo(&cb, "Items", "Filter...");
        assert_eq!(empty.find(NodeId(1)).unwrap().active_descendant, None);
        assert_eq!(empty.find(NodeId(2)).unwrap().set_size, Some(0));

        // set_disabled(true) blurs, closes popup, blocks inputs, allows WindowFocused(false).
        let dis_eff = cb.set_disabled(true);
        assert!(cb.is_disabled());
        assert!(!cb.is_input_focused());
        assert!(!cb.is_open());
        assert!(dis_eff.contains(&Effect::ClearFocus));
        assert!(cb.set_input_focused(true).is_empty());
        assert!(cb.open().is_empty());
        assert!(
            cb.handle_event(&InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Click,
            })
            .is_empty()
        );
        assert!(
            audit_combo(&cb, "Items", "Filter...")
                .find(NodeId(1))
                .unwrap()
                .disabled
        );
        assert!(
            cb.handle_event(&InputEvent::WindowFocused(false))
                .is_empty()
        );
    }
}
