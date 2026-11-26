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
    Disclosure, Effect, InputEvent, Key, NodeId, PointerButton, PopupOptions, PopupPosition,
    PressBehavior, Rect, Role, SelectionMode, SelectionModel, SemanticsNode, Size,
    compute_popup_position,
};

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

    pub const fn input_id(&self) -> NodeId {
        self.input_id
    }

    pub const fn popup_id(&self) -> NodeId {
        self.popup_id
    }

    pub const fn is_multi_select(&self) -> bool {
        self.multi_select
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_input_focused(&self) -> bool {
        self.input_focused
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
        let mut eff = self.selection.toggle(id);
        eff.push(Effect::SelectionChanged(self.selected_tags.clone()));
        eff.push(Effect::RequestRedraw);
        eff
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
            return vec![
                Effect::SelectionChanged(self.selected_tags.clone()),
                Effect::RequestRedraw,
            ];
        }

        self.query = label;
        self.highlighted = None;
        let mut effects = self.selection.select(id);
        effects.extend(self.disclosure.close());
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.input_id) {
                    self.input_focused = true;
                    let mut effects = vec![Effect::SetFocus(self.input_id)];
                    effects.extend(self.disclosure.open());
                    self.highlighted = self.first_enabled_filtered();
                    effects.push(Effect::RequestRedraw);
                    effects
                } else if self.is_open()
                    && let Some(id) = *target
                {
                    if self.items.iter().any(|i| i.id == id && !i.disabled) {
                        self.highlighted = Some(id);
                        self.press.pointer_down(*button, Some(id))
                    } else if id == self.popup_id {
                        Vec::new()
                    } else {
                        self.input_focused = false;
                        self.highlighted = None;
                        self.disclosure.close()
                    }
                } else {
                    self.input_focused = false;
                    self.highlighted = None;
                    let mut effects = self.disclosure.close();
                    effects.push(Effect::ClearFocus);
                    effects
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.select_item(id));
                }
                effects
            }
            InputEvent::KeyDown { key, .. } if self.input_focused => match key {
                Key::ArrowDown => {
                    let mut effects = if !self.is_open() {
                        self.disclosure.open()
                    } else {
                        Vec::new()
                    };
                    effects.extend(self.move_highlight(1));
                    effects
                }
                Key::ArrowUp => {
                    let mut effects = if !self.is_open() {
                        self.disclosure.open()
                    } else {
                        Vec::new()
                    };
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
                        self.highlighted = None;
                        self.disclosure.close()
                    } else if !self.query.is_empty() {
                        self.query.clear();
                        vec![Effect::RequestRedraw]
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
                    self.query.pop();
                    let mut effects = self.disclosure.open();
                    self.highlighted = self.first_enabled_filtered();
                    effects.push(Effect::RequestRedraw);
                    effects
                }
                Key::Character(text) => {
                    self.query.push_str(text);
                    let mut effects = self.disclosure.open();
                    self.highlighted = self.first_enabled_filtered();
                    effects.push(Effect::RequestRedraw);
                    effects
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                effects.extend(self.disclosure.close());
                effects
            }
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::ComboBox` + khi mở thêm `Role::Listbox` & `Role::ListboxOption`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        input_bounds: Rect,
        popup_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut input = SemanticsNode::new(self.input_id, Role::ComboBox, label)
            .with_bounds(input_bounds)
            .with_expanded(self.is_open())
            .with_text_value(self.query.clone());

        if !self.is_open() {
            return vec![input];
        }

        let visible = self.filtered_items();
        input = input.with_controls([self.popup_id]);
        if let Some(active) = self.highlighted
            && visible.iter().any(|i| i.id == active && !i.disabled)
        {
            input = input.with_active_descendant(active);
        }

        let mut nodes = Vec::with_capacity(visible.len() + 2);
        nodes.push(input);
        let len = visible.len();
        nodes.push(
            SemanticsNode::new(self.popup_id, Role::Listbox, "Suggestions")
                .with_bounds(popup_bounds)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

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
}
