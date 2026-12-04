//! Primitives `MenuBar` & `ContextMenu` hỗ trợ **Submenu đa cấp + `CheckboxMenuItem` + `RadioMenuItem` + `SafePolygon`**
//! chuẩn **WAI-ARIA APG Menu & Menu Bar**:
//! - Hỗ trợ mục hành động (`Action`), mục bật/tắt (`Checkbox`), mục chọn 1 trong nhóm (`Radio`), và `Submenu` lồng nhau bất kỳ độ sâu nào.
//! - Tích hợp [`SafePolygon`] giữ Submenu mở khi người dùng lia chuột chéo từ mục cha sang bảng con!
//! - Điều hướng đầy đủ bằng bàn phím (`ArrowLeft`/`ArrowRight`/`ArrowUp`/`ArrowDown`/`Home`/`End`/`Enter`/`Space`/`Escape`).
//! - Xuất đầy đủ cây `SemanticsNode` (`Role::MenuBar`, `Role::Menu`, `Role::MenuItem`) đạt 0 vi phạm WAI-ARIA 1.2!
//!
//! Spec: W3C WAI-ARIA APG Menu and Menubar Pattern + Apple HIG Context Menu

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, Effect, FocusRecovery, InputEvent, Key, NodeId, Orientation, Point,
    PointerButton, PopupKind, PopupOptions, PopupPosition, PressBehavior, Rect, Role, SafePolygon,
    SafePolygonHit, ScrollModel, SemanticAction, SemanticsNode, Size, compute_popup_position,
};

/// Phân loại một mục trong Menu / Submenu.
#[derive(Debug, Clone)]
pub enum MenuItemKind {
    /// Mục thực thi lệnh bình thường (đóng menu sau khi kích hoạt).
    Action,
    /// Mục bật/tắt (`CheckboxMenuItem` — `aria-checked`).
    Checkbox { checked: bool },
    /// Mục chọn 1 trong cùng `group` (`RadioMenuItem` — `aria-checked`).
    Radio { group: u32, selected: bool },
    /// Mục mở bảng con đa cấp (`Submenu`).
    Submenu {
        submenu_id: NodeId,
        items: Vec<MenuItem>,
    },
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub id: NodeId,
    pub label: Cow<'static, str>,
    pub disabled: bool,
    pub kind: MenuItemKind,
}

impl MenuItem {
    pub fn action(id: NodeId, label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            id,
            label: label.into(),
            disabled: false,
            kind: MenuItemKind::Action,
        }
    }

    pub fn checkbox(id: NodeId, label: impl Into<Cow<'static, str>>, checked: bool) -> Self {
        Self {
            id,
            label: label.into(),
            disabled: false,
            kind: MenuItemKind::Checkbox { checked },
        }
    }

    pub fn radio(
        id: NodeId,
        label: impl Into<Cow<'static, str>>,
        group: u32,
        selected: bool,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            disabled: false,
            kind: MenuItemKind::Radio { group, selected },
        }
    }

    pub fn submenu(
        id: NodeId,
        submenu_id: NodeId,
        label: impl Into<Cow<'static, str>>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            disabled: false,
            kind: MenuItemKind::Submenu {
                submenu_id,
                items: items.into_iter().collect(),
            },
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn is_checked(&self) -> Option<bool> {
        match &self.kind {
            MenuItemKind::Checkbox { checked } => Some(*checked),
            MenuItemKind::Radio { selected, .. } => Some(*selected),
            _ => None,
        }
    }

    pub fn semantics_node(&self, bounds: Rect, open_submenu_id: Option<NodeId>) -> SemanticsNode {
        let role = match self.kind {
            MenuItemKind::Checkbox { .. } => Role::MenuItemCheckBox,
            MenuItemKind::Radio { .. } => Role::MenuItemRadio,
            _ => Role::MenuItem,
        };
        let mut node = SemanticsNode::new(self.id, role, self.label.clone())
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_focusable_when_disabled(self.disabled);
        if let Some(checked) = self.is_checked() {
            node = node.with_checked(if checked {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            });
        }
        if let MenuItemKind::Submenu { submenu_id, .. } = self.kind {
            let expanded = open_submenu_id == Some(submenu_id);
            node = node.with_has_popup(PopupKind::Menu).with_expanded(expanded);
            if expanded {
                node = node.with_controls([submenu_id]);
            }
        }
        node
    }

    fn toggles_checked_state(&self) -> bool {
        self.is_checked().is_some()
    }
}

/// Một cấp bảng menu đang mở trong stack (gốc = cấp 0, submenu lồng nhau = cấp 1, 2...).
#[derive(Debug, Clone)]
struct OpenMenuLevel {
    menu_id: NodeId,
    /// `NodeId` của mục cha đã mở cấp này (`None` nếu là menu gốc của ContextMenu).
    parent_item_id: Option<NodeId>,
    /// Chỉ số mục đang được highlight trong cấp này.
    focused_index: Option<usize>,
    /// Hành lang an toàn `SafePolygon` nếu cấp này đang có submenu con mở ra.
    safe_polygon: Option<SafePolygon>,
    item_count: usize,
    row_height: f64,
    scroll: ScrollModel,
}

impl OpenMenuLevel {
    fn new(
        menu_id: NodeId,
        parent_item_id: Option<NodeId>,
        item_count: usize,
        focused_index: Option<usize>,
    ) -> Self {
        Self {
            menu_id,
            parent_item_id,
            focused_index,
            safe_polygon: None,
            item_count,
            row_height: 0.0,
            scroll: ScrollModel::new(menu_id, Size::default(), Size::default()),
        }
    }

    fn focus(&mut self, index: Option<usize>) {
        self.focused_index = index;
        if let Some(index) = index {
            self.scroll.scroll_into_view(Rect {
                y: index as f64 * self.row_height,
                height: self.row_height,
                ..Rect::default()
            });
        }
    }

    fn set_viewport(&mut self, row_height: f64, height: f64) {
        if self.row_height == row_height && self.scroll.viewport().height == height {
            return;
        }
        self.row_height = row_height;
        self.scroll.set_sizes(
            Size { width: 0.0, height },
            Size {
                width: 0.0,
                height: self.item_count as f64 * row_height,
            },
        );
        self.focus(self.focused_index);
    }

    fn offset_for_viewport(&self, row_height: f64, height: f64) -> f64 {
        if self.row_height == row_height && self.scroll.viewport().height == height {
            return self.scroll.offset_y();
        }
        let mut layout = self.clone();
        layout.set_viewport(row_height, height);
        layout.scroll.offset_y()
    }
}

/// Mục đỉnh trên thanh [`MenuBar`] (vd "File", "Edit", "View").
#[derive(Debug, Clone)]
pub struct MenuBarEntry {
    pub trigger_id: NodeId,
    pub menu_id: NodeId,
    pub label: Cow<'static, str>,
    pub disabled: bool,
    pub items: Vec<MenuItem>,
}

/// Thanh menu ngang chuẩn Desktop (`Role::MenuBar`) hỗ trợ submenu đa cấp + `SafePolygon`.
#[derive(Debug, Clone)]
pub struct MenuBar {
    bar_id: NodeId,
    entries: Vec<MenuBarEntry>,
    focused_entry: Option<usize>,
    /// Danh sách các cấp menu đang mở (rỗng nếu thanh menu đang đóng).
    open_stack: Vec<OpenMenuLevel>,
    active_entry: Option<usize>,
    recovery: FocusRecovery,
    press: PressBehavior,
}

impl MenuBar {
    pub fn new(bar_id: NodeId, entries: impl IntoIterator<Item = MenuBarEntry>) -> Self {
        let entries: Vec<MenuBarEntry> = entries.into_iter().collect();
        let first = entries
            .iter()
            .position(|e| !e.disabled)
            .or_else(|| (!entries.is_empty()).then_some(0));
        Self {
            bar_id,
            entries,
            focused_entry: first,
            open_stack: Vec::new(),
            active_entry: None,
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.bar_id
    }

    pub fn entries(&self) -> &[MenuBarEntry] {
        &self.entries
    }

    pub fn is_open(&self) -> bool {
        !self.open_stack.is_empty()
    }

    pub fn active_entry_index(&self) -> Option<usize> {
        self.active_entry
    }

    pub fn focused_entry_id(&self) -> Option<NodeId> {
        self.focused_entry
            .and_then(|i| self.entries.get(i))
            .map(|e| e.trigger_id)
    }

    pub fn active_trigger_id(&self) -> Option<NodeId> {
        self.active_entry
            .filter(|_| self.is_open())
            .and_then(|i| self.entries.get(i))
            .map(|e| e.trigger_id)
    }

    pub fn open_depth(&self) -> usize {
        self.open_stack.len()
    }

    /// Danh sách `NodeId` các bảng menu/submenu đang mở theo thứ tự từ ngoài vào trong.
    pub fn open_menu_ids(&self) -> Vec<NodeId> {
        self.open_stack.iter().map(|l| l.menu_id).collect()
    }

    pub fn pressed_item(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_level_viewport(&mut self, depth: usize, row_height: f64, height: f64) {
        if let Some(level) = self.open_stack.get_mut(depth) {
            level.set_viewport(row_height, height);
        }
    }

    pub fn level_scroll_offset(&self, depth: usize, row_height: f64, height: f64) -> f64 {
        self.open_stack
            .get(depth)
            .map_or(0.0, |level| level.offset_for_viewport(row_height, height))
    }

    fn open_item_location(&self, id: NodeId) -> Option<(usize, usize)> {
        (0..self.open_depth()).rev().find_map(|depth| {
            self.items_at_depth(depth)?
                .iter()
                .position(|item| item.id == id)
                .map(|index| (depth, index))
        })
    }

    fn scroll_menu(&mut self, id: NodeId, delta: f64) -> Vec<Effect> {
        let depth = self
            .open_stack
            .iter()
            .position(|level| level.menu_id == id)
            .or_else(|| self.open_item_location(id).map(|(depth, _)| depth));
        let Some(depth) = depth else {
            return Vec::new();
        };
        let focus = self.level_focused_item(depth);
        scroll_menu_level(&mut self.open_stack, &mut self.press, depth, delta, focus)
    }

    pub fn level_menu_id(&self, depth: usize) -> Option<NodeId> {
        self.open_stack.get(depth).map(|l| l.menu_id)
    }

    pub fn level_parent_item_id(&self, depth: usize) -> Option<NodeId> {
        self.open_stack.get(depth).and_then(|l| l.parent_item_id)
    }

    pub fn level_items(&self, depth: usize) -> Option<&[MenuItem]> {
        self.items_at_depth(depth)
    }

    pub fn level_focused_item(&self, depth: usize) -> Option<NodeId> {
        let level = self.open_stack.get(depth)?;
        let items = self.items_at_depth(depth)?;
        level
            .focused_index
            .and_then(|idx| items.get(idx))
            .map(|item| item.id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.bar_id
            || self.entries.iter().any(|entry| {
                entry.trigger_id == id
                    || entry.menu_id == id
                    || contains_item_or_submenu_recursive(&entry.items, id)
            })
    }

    pub fn set_focused_entry(&mut self, trigger_id: Option<NodeId>) -> Vec<Effect> {
        let Some(tid) = trigger_id else {
            return self.close_all(false);
        };
        let Some(idx) = self.entries.iter().position(|e| e.trigger_id == tid) else {
            return Vec::new();
        };
        if self.is_open() {
            let mut eff = self.close_all(false);
            self.focused_entry = Some(idx);
            eff.push(Effect::SetFocus(tid));
            if !eff.contains(&Effect::RequestRedraw) {
                eff.push(Effect::RequestRedraw);
            }
            return eff;
        }
        if self.focused_entry == Some(idx) {
            return Vec::new();
        }
        self.focused_entry = Some(idx);
        vec![Effect::SetFocus(tid), Effect::RequestRedraw]
    }

    pub fn compute_dropdown_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, popup_size, viewport, PopupOptions::default())
    }

    /// `NodeId` đang nhận tiêu điểm bàn phím hiện tại (có thể là mục trên thanh ngang hoặc trong submenu sâu nhất).
    pub fn focused_item_id(&self) -> Option<NodeId> {
        if let Some(top) = self.open_stack.last() {
            let items = self.items_at_depth(self.open_stack.len() - 1)?;
            return top.focused_index.and_then(|i| items.get(i)).map(|m| m.id);
        }
        self.focused_entry
            .and_then(|i| self.entries.get(i))
            .map(|e| e.trigger_id)
    }

    /// Tìm trạng thái `checked`/`selected` hiện tại của 1 `CheckboxMenuItem` / `RadioMenuItem` bất kỳ độ sâu nào.
    pub fn item_checked(&self, id: NodeId) -> Option<bool> {
        for e in &self.entries {
            if let Some(item) = find_item_recursive(&e.items, id) {
                return item.is_checked();
            }
        }
        None
    }

    fn items_at_depth(&self, depth: usize) -> Option<&[MenuItem]> {
        if depth >= self.open_stack.len() {
            return None;
        }
        let entry_idx = self.active_entry?;
        let mut items: &[MenuItem] = &self.entries.get(entry_idx)?.items;
        for level in self.open_stack.iter().skip(1).take(depth) {
            let parent_id = level.parent_item_id?;
            let found = items.iter().find(|i| i.id == parent_id)?;
            if let MenuItemKind::Submenu { items: sub, .. } = &found.kind {
                items = sub;
            } else {
                return None;
            }
        }
        Some(items)
    }

    fn items_at_depth_mut(&mut self, depth: usize) -> Option<&mut Vec<MenuItem>> {
        if depth >= self.open_stack.len() {
            return None;
        }
        let entry_idx = self.active_entry?;
        let parent_ids: Vec<NodeId> = self
            .open_stack
            .iter()
            .skip(1)
            .take(depth)
            .filter_map(|l| l.parent_item_id)
            .collect();
        let mut items: &mut Vec<MenuItem> = &mut self.entries.get_mut(entry_idx)?.items;
        for pid in parent_ids {
            let found = items.iter_mut().find(|i| i.id == pid)?;
            if let MenuItemKind::Submenu { items: sub, .. } = &mut found.kind {
                items = sub;
            } else {
                return None;
            }
        }
        Some(items)
    }

    fn open_entry(&mut self, idx: usize) -> Vec<Effect> {
        self.open_entry_with(idx, false)
    }

    fn open_entry_with(&mut self, idx: usize, select_last: bool) -> Vec<Effect> {
        let Some(entry) = self.entries.get(idx) else {
            return Vec::new();
        };
        let item_count = entry.items.len();
        if entry.disabled || item_count == 0 {
            return Vec::new();
        }
        let trigger_id = entry.trigger_id;
        let menu_id = entry.menu_id;
        let item_idx = if select_last { item_count - 1 } else { 0 };
        let item_id = entry.items[item_idx].id;

        let mut eff = self.press.cancel();
        for level in self.open_stack.drain(..).rev() {
            if level.menu_id != menu_id {
                eff.push(Effect::OpenChanged {
                    target: level.menu_id,
                    open: false,
                });
            }
        }

        self.focused_entry = Some(idx);
        self.active_entry = Some(idx);
        self.recovery.capture(Some(trigger_id));
        self.open_stack.push(OpenMenuLevel::new(
            menu_id,
            None,
            item_count,
            Some(item_idx),
        ));

        eff.push(Effect::OpenChanged {
            target: menu_id,
            open: true,
        });
        eff.push(Effect::RequestRedraw);
        eff.push(Effect::SetFocus(item_id));
        eff
    }

    pub fn close_all(&mut self, restore_focus: bool) -> Vec<Effect> {
        let mut eff = self.press.cancel();
        if self.open_stack.is_empty() {
            return eff;
        }
        for level in self.open_stack.drain(..).rev() {
            eff.push(Effect::OpenChanged {
                target: level.menu_id,
                open: false,
            });
        }
        self.active_entry = None;
        if restore_focus {
            eff.extend(self.recovery.restore());
        } else {
            self.recovery.clear();
            eff.push(Effect::ClearFocus);
        }
        eff.push(Effect::RequestRedraw);
        eff
    }

    /// Mở submenu từ mục đang focus (hoặc theo `parent_item_id` ở `depth`), kèm `SafePolygon` nếu mở bằng chuột.
    pub fn open_submenu_with_polygon(
        &mut self,
        depth: usize,
        item_idx: usize,
        polygon: Option<SafePolygon>,
    ) -> Vec<Effect> {
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let MenuItemKind::Submenu {
            submenu_id,
            items: sub_items,
        } = &item.kind
        else {
            return Vec::new();
        };
        let parent_id = item.id;
        let submenu_id = *submenu_id;
        let item_count = sub_items.len();
        let Some(first_sub_id) = sub_items.first().map(|item| item.id) else {
            return Vec::new();
        };

        // Nếu đang mở sẵn đúng submenu này ở depth + 1 -> cập nhật focus/polygon.
        if self
            .open_stack
            .get(depth + 1)
            .is_some_and(|l| l.menu_id == submenu_id)
        {
            if let Some(lvl) = self.open_stack.get_mut(depth) {
                lvl.focus(Some(item_idx));
                lvl.safe_polygon = polygon;
            }
            let mut eff = Vec::new();
            if self.open_stack.len() == depth + 2
                && let Some(sub_lvl) = self.open_stack.get_mut(depth + 1)
                && sub_lvl.focused_index.is_none()
            {
                sub_lvl.focus(Some(0));
                eff.push(Effect::SetFocus(first_sub_id));
            }
            return eff;
        }

        // Đóng các cấp sâu hơn cũ nếu có.
        let mut eff = self.close_deeper_than(depth);
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focus(Some(item_idx));
            lvl.safe_polygon = polygon;
        }
        self.open_stack.push(OpenMenuLevel::new(
            submenu_id,
            Some(parent_id),
            item_count,
            Some(0),
        ));
        eff.push(Effect::OpenChanged {
            target: submenu_id,
            open: true,
        });
        eff.push(Effect::SetFocus(first_sub_id));
        eff.push(Effect::RequestRedraw);
        eff
    }

    fn close_deeper_than(&mut self, depth: usize) -> Vec<Effect> {
        let mut effects = close_levels_deeper_than(&mut self.open_stack, depth);
        if !effects.is_empty() {
            self.press.cancel_into(&mut effects);
        }
        effects
    }

    fn pop_submenu(&mut self) -> Vec<Effect> {
        if self.open_stack.len() <= 1 {
            return Vec::new();
        }
        let mut eff = self.press.cancel();
        if let Some(popped) = self.open_stack.pop() {
            eff.push(Effect::OpenChanged {
                target: popped.menu_id,
                open: false,
            });
            if let Some(pid) = popped.parent_item_id {
                let parent_depth = self.open_stack.len() - 1;
                self.open_stack[parent_depth].safe_polygon = None;
                if let Some(items) = self.items_at_depth(parent_depth)
                    && let Some(pidx) = items.iter().position(|i| i.id == pid)
                {
                    self.open_stack[parent_depth].focus(Some(pidx));
                }
                eff.push(Effect::SetFocus(pid));
            }
            eff.push(Effect::RequestRedraw);
        }
        eff
    }

    fn typeahead_on_bar(&mut self, ch: &str) -> Vec<Effect> {
        let matched = typeahead_index_by(self.entries.len(), self.focused_entry, ch, |i| {
            self.entries[i].label.as_ref()
        });
        if let Some(nidx) = matched {
            self.focused_entry = Some(nidx);
            vec![
                Effect::SetFocus(self.entries[nidx].trigger_id),
                Effect::RequestRedraw,
            ]
        } else {
            Vec::new()
        }
    }

    fn typeahead_on_active_level(&mut self, ch: &str) -> Vec<Effect> {
        let Some(depth) = self.open_stack.len().checked_sub(1) else {
            return Vec::new();
        };
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let cur = self.open_stack[depth].focused_index;
        let matched = typeahead_index_by(items.len(), cur, ch, |i| items[i].label.as_ref());
        if let Some(nidx) = matched {
            let nid = items[nidx].id;
            self.open_stack[depth].focus(Some(nidx));
            vec![Effect::SetFocus(nid), Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    /// Đánh giá `SafePolygon` khi chuột di chuyển: giữ submenu mở nếu chuột đi chéo trong hành lang,
    /// tự đóng submenu nếu chuột thoát hẳn ra ngoài hành lang!
    pub fn handle_pointer_move_for_submenu(&mut self, position: Point) -> Vec<Effect> {
        if self.open_stack.len() < 2 {
            return Vec::new();
        }
        let parent_depth = self.open_stack.len() - 2;
        let Some(poly) = self.open_stack[parent_depth].safe_polygon.as_mut() else {
            return Vec::new();
        };
        match poly.evaluate(position) {
            SafePolygonHit::EnteredTarget => {
                // Chuột đã vào bảng con -> hoàn thành hành trình an toàn!
                self.open_stack[parent_depth].safe_polygon = None;
                Vec::new()
            }
            SafePolygonHit::InsideTrigger | SafePolygonHit::InsideCorridor => Vec::new(),
            SafePolygonHit::Outside => self.pop_submenu(),
        }
    }

    fn focus_and_activate_item(&mut self, depth: usize, item_idx: usize) -> Vec<Effect> {
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let item_id = item.id;
        let is_non_closing_leaf = item.toggles_checked_state();
        let mut eff = if is_non_closing_leaf {
            self.close_deeper_than(depth)
        } else {
            Vec::new()
        };
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focus(Some(item_idx));
        }
        if is_non_closing_leaf {
            eff.push(Effect::SetFocus(item_id));
        }
        eff.extend(self.activate_at(depth, item_idx));
        eff
    }

    fn activate_key(&mut self, depth: usize, item_idx: usize, key: &Key) -> Vec<Effect> {
        let close_after = *key == Key::Enter
            && self
                .items_at_depth(depth)
                .and_then(|items| items.get(item_idx))
                .is_some_and(|item| !item.disabled && item.toggles_checked_state());
        let mut effects = self.press.cancel();
        effects.extend(self.activate_at(depth, item_idx));
        if close_after {
            effects.extend(self.close_all(true));
        }
        effects
    }

    fn activate_at(&mut self, depth: usize, item_idx: usize) -> Vec<Effect> {
        let Some(items) = self.items_at_depth_mut(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get_mut(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let item_id = item.id;
        match &mut item.kind {
            MenuItemKind::Action => {
                let mut eff = vec![Effect::Activated(item_id)];
                eff.extend(self.close_all(true));
                eff
            }
            MenuItemKind::Checkbox { .. } | MenuItemKind::Radio { .. } => {
                activate_leaf_or_radio(items, item_idx)
            }
            MenuItemKind::Submenu { .. } => self.open_submenu_with_polygon(depth, item_idx, None),
        }
    }

    fn step_entry(&mut self, delta: isize, auto_open: bool) -> Vec<Effect> {
        let len = self.entries.len();
        if len == 0 {
            return Vec::new();
        }
        let current = self.focused_entry.unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(len as isize) as usize;
        if auto_open && !self.entries[next].disabled && !self.entries[next].items.is_empty() {
            if self.active_entry == Some(next) {
                return Vec::new();
            }
            return self.open_entry(next);
        }
        let mut effects = self.close_all(false);
        self.focused_entry = Some(next);
        effects.push(Effect::SetFocus(self.entries[next].trigger_id));
        effects.push(Effect::RequestRedraw);
        effects
    }

    fn activate_target(&mut self, id: NodeId) -> Vec<Effect> {
        if let Some(idx) = self
            .entries
            .iter()
            .position(|entry| entry.trigger_id == id && !entry.disabled)
        {
            return if self.active_entry == Some(idx) && self.is_open() {
                self.close_all(true)
            } else {
                self.open_entry(idx)
            };
        }
        if let Some((depth, index)) = self.open_item_location(id) {
            return self.focus_and_activate_item(depth, index);
        }
        Vec::new()
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if let Some(id) = *target {
                    if let Some(entry) = self.entries.iter().find(|entry| entry.trigger_id == id) {
                        return self
                            .press
                            .pointer_down(PointerButton::Primary, (!entry.disabled).then_some(id));
                    }
                    if let Some((depth, index)) = self.open_item_location(id) {
                        let enabled = self
                            .items_at_depth(depth)
                            .is_some_and(|items| !items[index].disabled);
                        return self
                            .press
                            .pointer_down(PointerButton::Primary, enabled.then_some(id));
                    }
                    if id == self.bar_id || self.open_stack.iter().any(|level| level.menu_id == id)
                    {
                        return self.press.cancel();
                    }
                }
                self.close_all(false)
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let mut effects = self.press.pointer_up(PointerButton::Primary, *target);
                if let Some(&Effect::Activated(id)) = effects.last() {
                    effects.pop();
                    effects.extend(self.activate_target(id));
                }
                effects
            }
            InputEvent::PointerWheel {
                target: Some(id),
                delta_y,
                ..
            } => self.scroll_menu(*id, -*delta_y),
            InputEvent::PointerMoved { position, target } if self.press.pressed().is_none() => {
                if self.is_open()
                    && let Some(tid) = *target
                    && let Some(idx) = self
                        .entries
                        .iter()
                        .position(|e| e.trigger_id == tid && !e.disabled)
                    && self.active_entry != Some(idx)
                {
                    return self.open_entry(idx);
                }
                self.handle_pointer_move_for_submenu(*position)
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                if !self.is_open() {
                    match key {
                        Key::ArrowRight => self.step_entry(1, false),
                        Key::ArrowLeft => self.step_entry(-1, false),
                        Key::Home => {
                            if let Some(first) = self.entries.first() {
                                self.focused_entry = Some(0);
                                vec![Effect::SetFocus(first.trigger_id), Effect::RequestRedraw]
                            } else {
                                Vec::new()
                            }
                        }
                        Key::End => {
                            if let Some(last) = self.entries.last() {
                                self.focused_entry = Some(self.entries.len() - 1);
                                vec![Effect::SetFocus(last.trigger_id), Effect::RequestRedraw]
                            } else {
                                Vec::new()
                            }
                        }
                        Key::ArrowDown | Key::Enter | Key::Space if !*repeat => {
                            if let Some(idx) = self.focused_entry {
                                self.open_entry_with(idx, false)
                            } else {
                                Vec::new()
                            }
                        }
                        Key::ArrowUp if !*repeat => {
                            if let Some(idx) = self.focused_entry {
                                self.open_entry_with(idx, true)
                            } else {
                                Vec::new()
                            }
                        }
                        Key::Character(ch) if !*repeat => self.typeahead_on_bar(ch),
                        _ => Vec::new(),
                    }
                } else {
                    let depth = self.open_stack.len() - 1;
                    match key {
                        Key::Tab => self.close_all(false),
                        Key::Escape => {
                            if self.open_stack.len() > 1 {
                                self.pop_submenu()
                            } else {
                                self.close_all(true)
                            }
                        }
                        Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                            let Some(items) = self.items_at_depth(depth) else {
                                return Vec::new();
                            };
                            let cur = self.open_stack[depth].focused_index;
                            let next = next_menu_index(items, cur, key);
                            if let Some(nidx) = next {
                                let nid = items[nidx].id;
                                self.open_stack[depth].focus(Some(nidx));
                                vec![Effect::SetFocus(nid), Effect::RequestRedraw]
                            } else {
                                Vec::new()
                            }
                        }
                        Key::ArrowRight => {
                            if let Some(fidx) = self.open_stack[depth].focused_index
                                && let Some(items) = self.items_at_depth(depth)
                                && let Some(item) = items.get(fidx)
                                && !item.disabled
                                && matches!(item.kind, MenuItemKind::Submenu { .. })
                            {
                                return self.open_submenu_with_polygon(depth, fidx, None);
                            }
                            // Không phải submenu -> chuyển sang menu đỉnh bên phải trên MenuBar!
                            self.step_entry(1, true)
                        }
                        Key::ArrowLeft => {
                            if self.open_stack.len() > 1 {
                                self.pop_submenu()
                            } else {
                                self.step_entry(-1, true)
                            }
                        }
                        Key::Enter | Key::Space if !*repeat => {
                            if let Some(fidx) = self.open_stack[depth].focused_index {
                                self.activate_key(depth, fidx, key)
                            } else {
                                Vec::new()
                            }
                        }
                        Key::Character(ch) if !*repeat => self.typeahead_on_active_level(ch),
                        _ => Vec::new(),
                    }
                }
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Focus => {
                    if let Some(idx) = self.entries.iter().position(|e| e.trigger_id == *target) {
                        return self.set_focused_entry(Some(self.entries[idx].trigger_id));
                    }
                    for depth in 0..self.open_stack.len() {
                        if let Some(items) = self.items_at_depth(depth)
                            && let Some(iidx) = items.iter().position(|i| i.id == *target)
                        {
                            let mut eff = self.close_deeper_than(depth);
                            self.open_stack[depth].focus(Some(iidx));
                            eff.push(Effect::SetFocus(*target));
                            eff.push(Effect::RequestRedraw);
                            return eff;
                        }
                    }
                    Vec::new()
                }
                SemanticAction::Click => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.activate_target(*target));
                    effects
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => self.close_all(false),
            _ => Vec::new(),
        }
    }

    /// Xuất cây `SemanticsNode` chuẩn WAI-ARIA 1.2 (`MenuBar` -> `MenuItem` + các `Menu` đang mở).
    pub fn semantics_nodes(
        &self,
        bar_label: impl Into<Cow<'static, str>>,
        bar_bounds: Rect,
        node_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::new();
        let len = self.entries.len();
        nodes.push(
            SemanticsNode::new(self.bar_id, Role::MenuBar, bar_label)
                .with_bounds(bar_bounds)
                .with_orientation(Orientation::Horizontal)
                .with_set_size(len)
                .with_children(self.entries.iter().flat_map(|entry| {
                    [
                        Some(entry.trigger_id),
                        self.level_menu_id(0).filter(|id| *id == entry.menu_id),
                    ]
                    .into_iter()
                    .flatten()
                })),
        );
        for (idx, entry) in self.entries.iter().enumerate() {
            let expanded = self.active_entry == Some(idx) && self.is_open();
            let mut trig =
                SemanticsNode::new(entry.trigger_id, Role::MenuItem, entry.label.clone())
                    .with_bounds(node_bounds(entry.trigger_id))
                    .with_disabled(entry.disabled)
                    .with_focusable_when_disabled(entry.disabled)
                    .with_has_popup(PopupKind::Menu)
                    .with_expanded(expanded)
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len);
            if expanded {
                trig = trig.with_controls([entry.menu_id]);
            }
            nodes.push(trig);
        }

        let root_label = self
            .active_entry
            .and_then(|idx| self.entries.get(idx))
            .map(|e| e.label.clone())
            .unwrap_or(Cow::Borrowed("Menu"));

        // Thêm các bảng Menu / Submenu đang mở
        for depth in 0..self.open_stack.len() {
            let menu_id = self.open_stack[depth].menu_id;
            if let Some(items) = self.items_at_depth(depth) {
                let label = if depth == 0 {
                    root_label.clone()
                } else if let Some(pid) = self.open_stack[depth].parent_item_id
                    && let Some(parent_items) = self.items_at_depth(depth - 1)
                    && let Some(parent) = parent_items.iter().find(|i| i.id == pid)
                {
                    parent.label.clone()
                } else {
                    Cow::Borrowed("Menu")
                };
                let open_sub = self.open_stack.get(depth + 1).map(|l| l.menu_id);
                push_menu_semantics(menu_id, label, items, open_sub, &node_bounds, &mut nodes);
            }
        }
        nodes
    }
}

/// Menu chuột phải (`ContextMenu`) hỗ trợ Submenu đa cấp + Checkbox + Radio + `SafePolygon`.
#[derive(Debug, Clone)]
pub struct ContextMenu {
    menu_id: NodeId,
    trigger_id: Option<NodeId>,
    trigger_focused: bool,
    items: Vec<MenuItem>,
    anchor_point: Point,
    open_stack: Vec<OpenMenuLevel>,
    recovery: FocusRecovery,
    press: PressBehavior,
}

impl ContextMenu {
    pub fn new(menu_id: NodeId, items: impl IntoIterator<Item = MenuItem>) -> Self {
        Self {
            menu_id,
            trigger_id: None,
            trigger_focused: false,
            items: items.into_iter().collect(),
            anchor_point: Point::default(),
            open_stack: Vec::new(),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
        }
    }

    pub const fn with_trigger(mut self, trigger_id: NodeId) -> Self {
        self.trigger_id = Some(trigger_id);
        self
    }

    pub const fn id(&self) -> NodeId {
        self.menu_id
    }

    pub const fn trigger_id(&self) -> Option<NodeId> {
        self.trigger_id
    }

    pub const fn is_trigger_focused(&self) -> bool {
        self.trigger_focused
    }

    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.is_open() {
            return if focused {
                self.close_with_focus(true)
            } else {
                Vec::new()
            };
        }
        if self.trigger_focused == focused {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            match self.trigger_id {
                Some(tid) => vec![Effect::SetFocus(tid), Effect::RequestRedraw],
                None => vec![Effect::RequestRedraw],
            }
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn is_open(&self) -> bool {
        !self.open_stack.is_empty()
    }

    pub const fn anchor_point(&self) -> Point {
        self.anchor_point
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    pub fn open_depth(&self) -> usize {
        self.open_stack.len()
    }

    pub fn open_menu_ids(&self) -> Vec<NodeId> {
        self.open_stack.iter().map(|l| l.menu_id).collect()
    }

    pub fn pressed_item(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_level_viewport(&mut self, depth: usize, row_height: f64, height: f64) {
        if let Some(level) = self.open_stack.get_mut(depth) {
            level.set_viewport(row_height, height);
        }
    }

    pub fn level_scroll_offset(&self, depth: usize, row_height: f64, height: f64) -> f64 {
        self.open_stack
            .get(depth)
            .map_or(0.0, |level| level.offset_for_viewport(row_height, height))
    }

    fn open_item_location(&self, id: NodeId) -> Option<(usize, usize)> {
        (0..self.open_depth()).rev().find_map(|depth| {
            self.items_at_depth(depth)?
                .iter()
                .position(|item| item.id == id)
                .map(|index| (depth, index))
        })
    }

    fn scroll_menu(&mut self, id: NodeId, delta: f64) -> Vec<Effect> {
        let depth = self
            .open_stack
            .iter()
            .position(|level| level.menu_id == id)
            .or_else(|| self.open_item_location(id).map(|(depth, _)| depth));
        let Some(depth) = depth else {
            return Vec::new();
        };
        let focus = self.level_focused_item(depth);
        scroll_menu_level(&mut self.open_stack, &mut self.press, depth, delta, focus)
    }

    pub fn level_menu_id(&self, depth: usize) -> Option<NodeId> {
        self.open_stack.get(depth).map(|l| l.menu_id)
    }

    pub fn level_parent_item_id(&self, depth: usize) -> Option<NodeId> {
        self.open_stack.get(depth).and_then(|l| l.parent_item_id)
    }

    pub fn level_items(&self, depth: usize) -> Option<&[MenuItem]> {
        self.items_at_depth(depth)
    }

    pub fn level_focused_item(&self, depth: usize) -> Option<NodeId> {
        let level = self.open_stack.get(depth)?;
        let items = self.items_at_depth(depth)?;
        level
            .focused_index
            .and_then(|idx| items.get(idx))
            .map(|item| item.id)
    }

    pub fn focused_item(&self) -> Option<NodeId> {
        self.open_stack
            .len()
            .checked_sub(1)
            .and_then(|depth| self.level_focused_item(depth))
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.trigger_id == Some(id)
            || id == self.menu_id
            || contains_item_or_submenu_recursive(&self.items, id)
    }

    pub fn open_at(&mut self, point: Point) -> Vec<Effect> {
        self.open_at_with_focus(point, self.trigger_id)
    }

    pub fn open_at_with_focus(
        &mut self,
        point: Point,
        return_focus_to: Option<NodeId>,
    ) -> Vec<Effect> {
        let Some(first_id) = self.items.first().map(|item| item.id) else {
            return Vec::new();
        };
        let mut eff = self.press.cancel();
        for level in self.open_stack.drain(..).rev() {
            if level.menu_id != self.menu_id {
                eff.push(Effect::OpenChanged {
                    target: level.menu_id,
                    open: false,
                });
            }
        }
        self.anchor_point = point;
        self.trigger_focused = false;
        self.recovery.capture(return_focus_to);
        self.open_stack.push(OpenMenuLevel::new(
            self.menu_id,
            None,
            self.items.len(),
            Some(0),
        ));
        eff.push(Effect::OpenChanged {
            target: self.menu_id,
            open: true,
        });
        eff.push(Effect::RequestRedraw);
        eff.push(Effect::SetFocus(first_id));
        eff
    }

    pub fn close(&mut self) -> Vec<Effect> {
        self.close_with_focus(true)
    }

    pub fn close_with_focus(&mut self, restore_focus: bool) -> Vec<Effect> {
        let mut eff = self.press.cancel();
        if self.open_stack.is_empty() {
            return eff;
        }
        let had_item_focus = self.focused_item().is_some();
        for level in self.open_stack.drain(..).rev() {
            eff.push(Effect::OpenChanged {
                target: level.menu_id,
                open: false,
            });
        }
        if restore_focus {
            let restored = self.recovery.restore();
            self.trigger_focused = self
                .trigger_id
                .is_some_and(|tid| restored.contains(&Effect::SetFocus(tid)));
            eff.extend(restored);
        } else {
            self.trigger_focused = false;
            self.recovery.clear();
            if had_item_focus || self.trigger_id.is_some() {
                eff.push(Effect::ClearFocus);
            }
        }
        if !eff.contains(&Effect::RequestRedraw) {
            eff.push(Effect::RequestRedraw);
        }
        eff
    }

    pub fn compute_popup_rect(&self, popup_size: Size, viewport: Size) -> PopupPosition {
        let anchor_rect = Rect {
            x: self.anchor_point.x,
            y: self.anchor_point.y,
            width: 1.0,
            height: 1.0,
        };
        compute_popup_position(anchor_rect, popup_size, viewport, PopupOptions::default())
    }

    pub fn item_checked(&self, id: NodeId) -> Option<bool> {
        find_item_recursive(&self.items, id).and_then(MenuItem::is_checked)
    }

    fn items_at_depth(&self, depth: usize) -> Option<&[MenuItem]> {
        if depth >= self.open_stack.len() {
            return None;
        }
        let mut items: &[MenuItem] = &self.items;
        for level in self.open_stack.iter().skip(1).take(depth) {
            let pid = level.parent_item_id?;
            let found = items.iter().find(|i| i.id == pid)?;
            if let MenuItemKind::Submenu { items: sub, .. } = &found.kind {
                items = sub;
            } else {
                return None;
            }
        }
        Some(items)
    }

    fn items_at_depth_mut(&mut self, depth: usize) -> Option<&mut Vec<MenuItem>> {
        if depth >= self.open_stack.len() {
            return None;
        }
        let pids: Vec<NodeId> = self
            .open_stack
            .iter()
            .skip(1)
            .take(depth)
            .filter_map(|l| l.parent_item_id)
            .collect();
        let mut items: &mut Vec<MenuItem> = &mut self.items;
        for pid in pids {
            let found = items.iter_mut().find(|i| i.id == pid)?;
            if let MenuItemKind::Submenu { items: sub, .. } = &mut found.kind {
                items = sub;
            } else {
                return None;
            }
        }
        Some(items)
    }

    pub fn open_submenu_with_polygon(
        &mut self,
        depth: usize,
        item_idx: usize,
        polygon: Option<SafePolygon>,
    ) -> Vec<Effect> {
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let MenuItemKind::Submenu {
            submenu_id,
            items: sub_items,
        } = &item.kind
        else {
            return Vec::new();
        };
        let parent_id = item.id;
        let submenu_id = *submenu_id;
        let item_count = sub_items.len();
        let Some(first_id) = sub_items.first().map(|item| item.id) else {
            return Vec::new();
        };

        if self
            .open_stack
            .get(depth + 1)
            .is_some_and(|l| l.menu_id == submenu_id)
        {
            if let Some(lvl) = self.open_stack.get_mut(depth) {
                lvl.focus(Some(item_idx));
                lvl.safe_polygon = polygon;
            }
            let mut eff = Vec::new();
            if self.open_stack.len() == depth + 2
                && let Some(sub_lvl) = self.open_stack.get_mut(depth + 1)
                && sub_lvl.focused_index.is_none()
            {
                sub_lvl.focus(Some(0));
                eff.push(Effect::SetFocus(first_id));
            }
            return eff;
        }

        let mut eff = self.close_deeper_than(depth);
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focus(Some(item_idx));
            lvl.safe_polygon = polygon;
        }
        self.open_stack.push(OpenMenuLevel::new(
            submenu_id,
            Some(parent_id),
            item_count,
            Some(0),
        ));
        eff.push(Effect::OpenChanged {
            target: submenu_id,
            open: true,
        });
        eff.push(Effect::SetFocus(first_id));
        eff.push(Effect::RequestRedraw);
        eff
    }

    fn close_deeper_than(&mut self, depth: usize) -> Vec<Effect> {
        let mut effects = close_levels_deeper_than(&mut self.open_stack, depth);
        if !effects.is_empty() {
            self.press.cancel_into(&mut effects);
        }
        effects
    }

    fn pop_submenu(&mut self) -> Vec<Effect> {
        if self.open_stack.len() <= 1 {
            return Vec::new();
        }
        let mut eff = self.press.cancel();
        if let Some(popped) = self.open_stack.pop() {
            eff.push(Effect::OpenChanged {
                target: popped.menu_id,
                open: false,
            });
            if let Some(pid) = popped.parent_item_id {
                let parent_depth = self.open_stack.len() - 1;
                self.open_stack[parent_depth].safe_polygon = None;
                if let Some(items) = self.items_at_depth(parent_depth)
                    && let Some(pidx) = items.iter().position(|i| i.id == pid)
                {
                    self.open_stack[parent_depth].focus(Some(pidx));
                }
                eff.push(Effect::SetFocus(pid));
            }
            eff.push(Effect::RequestRedraw);
        }
        eff
    }

    fn typeahead_on_active_level(&mut self, ch: &str) -> Vec<Effect> {
        let Some(depth) = self.open_stack.len().checked_sub(1) else {
            return Vec::new();
        };
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let cur = self.open_stack[depth].focused_index;
        let matched = typeahead_index_by(items.len(), cur, ch, |i| items[i].label.as_ref());
        if let Some(nidx) = matched {
            let nid = items[nidx].id;
            self.open_stack[depth].focus(Some(nidx));
            vec![Effect::SetFocus(nid), Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    fn focus_and_activate_item(&mut self, depth: usize, item_idx: usize) -> Vec<Effect> {
        let Some(items) = self.items_at_depth(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let item_id = item.id;
        let is_non_closing_leaf = item.toggles_checked_state();
        let mut eff = if is_non_closing_leaf {
            self.close_deeper_than(depth)
        } else {
            Vec::new()
        };
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focus(Some(item_idx));
        }
        if is_non_closing_leaf {
            eff.push(Effect::SetFocus(item_id));
        }
        eff.extend(self.activate_at(depth, item_idx));
        eff
    }

    fn activate_key(&mut self, depth: usize, item_idx: usize, key: &Key) -> Vec<Effect> {
        let close_after = *key == Key::Enter
            && self
                .items_at_depth(depth)
                .and_then(|items| items.get(item_idx))
                .is_some_and(|item| !item.disabled && item.toggles_checked_state());
        let mut effects = self.press.cancel();
        effects.extend(self.activate_at(depth, item_idx));
        if close_after {
            effects.extend(self.close_with_focus(true));
        }
        effects
    }

    fn activate_at(&mut self, depth: usize, item_idx: usize) -> Vec<Effect> {
        let Some(items) = self.items_at_depth_mut(depth) else {
            return Vec::new();
        };
        let Some(item) = items.get_mut(item_idx) else {
            return Vec::new();
        };
        if item.disabled {
            return Vec::new();
        }
        let item_id = item.id;
        match &mut item.kind {
            MenuItemKind::Action => {
                let mut eff = vec![Effect::Activated(item_id)];
                eff.extend(self.close());
                eff
            }
            MenuItemKind::Checkbox { .. } | MenuItemKind::Radio { .. } => {
                activate_leaf_or_radio(items, item_idx)
            }
            MenuItemKind::Submenu { .. } => self.open_submenu_with_polygon(depth, item_idx, None),
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, trigger_region: Rect) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } if trigger_region.contains(*position) => self.open_at(*position),
            InputEvent::PointerDown {
                button: PointerButton::Secondary,
                ..
            } if self.is_open() => self.close_with_focus(false),
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if self.is_open() {
                    if let Some(id) = *target {
                        if let Some((depth, index)) = self.open_item_location(id) {
                            let enabled = self
                                .items_at_depth(depth)
                                .is_some_and(|items| !items[index].disabled);
                            return self
                                .press
                                .pointer_down(PointerButton::Primary, enabled.then_some(id));
                        }
                        if self.open_stack.iter().any(|level| level.menu_id == id) {
                            return self.press.cancel();
                        }
                    }
                    self.close_with_focus(false)
                } else if self.trigger_id.is_some() && *target == self.trigger_id {
                    self.set_trigger_focused(true)
                } else if self.trigger_id.is_some() && self.trigger_focused {
                    self.set_trigger_focused(false)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let mut effects = self.press.pointer_up(PointerButton::Primary, *target);
                if let Some(&Effect::Activated(id)) = effects.last() {
                    effects.pop();
                    if let Some((depth, index)) = self.open_item_location(id) {
                        effects.extend(self.focus_and_activate_item(depth, index));
                    }
                }
                effects
            }
            InputEvent::PointerWheel {
                target: Some(id),
                delta_y,
                ..
            } => self.scroll_menu(*id, -*delta_y),
            InputEvent::PointerMoved { position, .. }
                if self.open_stack.len() >= 2 && self.press.pressed().is_none() =>
            {
                let pdepth = self.open_stack.len() - 2;
                if let Some(poly) = self.open_stack[pdepth].safe_polygon.as_mut() {
                    match poly.evaluate(*position) {
                        SafePolygonHit::EnteredTarget => {
                            self.open_stack[pdepth].safe_polygon = None;
                        }
                        SafePolygonHit::Outside => return self.pop_submenu(),
                        _ => {}
                    }
                }
                Vec::new()
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                if !self.is_open() {
                    if *key == Key::F10 && !*repeat && modifiers.shift && self.trigger_focused {
                        let center = Point {
                            x: trigger_region.x + trigger_region.width * 0.5,
                            y: trigger_region.y + trigger_region.height * 0.5,
                        };
                        return self.open_at_with_focus(center, self.trigger_id);
                    }
                    return Vec::new();
                }

                let depth = self.open_stack.len() - 1;
                match key {
                    Key::Tab => self.close_with_focus(false),
                    Key::Escape => {
                        if self.open_stack.len() > 1 {
                            self.pop_submenu()
                        } else {
                            self.close_with_focus(true)
                        }
                    }
                    Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                        let Some(items) = self.items_at_depth(depth) else {
                            return Vec::new();
                        };
                        if let Some(nidx) =
                            next_menu_index(items, self.open_stack[depth].focused_index, key)
                        {
                            let nid = items[nidx].id;
                            self.open_stack[depth].focus(Some(nidx));
                            return vec![Effect::SetFocus(nid), Effect::RequestRedraw];
                        }
                        Vec::new()
                    }
                    Key::ArrowRight => {
                        if let Some(fidx) = self.open_stack[depth].focused_index {
                            self.open_submenu_with_polygon(depth, fidx, None)
                        } else {
                            Vec::new()
                        }
                    }
                    Key::ArrowLeft if self.open_stack.len() > 1 => self.pop_submenu(),
                    Key::Enter | Key::Space if !*repeat => {
                        if let Some(fidx) = self.open_stack[depth].focused_index {
                            self.activate_key(depth, fidx, key)
                        } else {
                            Vec::new()
                        }
                    }
                    Key::Character(ch) if !*repeat => self.typeahead_on_active_level(ch),
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Click if self.is_open() => {
                    let mut effects = self.press.cancel();
                    if let Some((depth, index)) = self.open_item_location(*target) {
                        effects.extend(self.focus_and_activate_item(depth, index));
                    }
                    effects
                }
                SemanticAction::Focus => {
                    if !self.is_open() {
                        if self.trigger_id == Some(*target) {
                            return self.set_trigger_focused(true);
                        }
                        return Vec::new();
                    }
                    for depth in 0..self.open_stack.len() {
                        if let Some(items) = self.items_at_depth(depth)
                            && let Some(iidx) = items.iter().position(|i| i.id == *target)
                        {
                            let mut eff = self.close_deeper_than(depth);
                            self.open_stack[depth].focus(Some(iidx));
                            eff.push(Effect::SetFocus(*target));
                            eff.push(Effect::RequestRedraw);
                            return eff;
                        }
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => self.close_with_focus(false),
            _ => Vec::new(),
        }
    }

    pub fn semantics_nodes(&self, node_bounds: impl Fn(NodeId) -> Rect) -> Vec<SemanticsNode> {
        let mut nodes = Vec::new();
        for depth in 0..self.open_stack.len() {
            let menu_id = self.open_stack[depth].menu_id;
            if let Some(items) = self.items_at_depth(depth) {
                let label = if depth == 0 {
                    Cow::Borrowed("Context menu")
                } else if let Some(pid) = self.open_stack[depth].parent_item_id
                    && let Some(parent_items) = self.items_at_depth(depth - 1)
                    && let Some(parent) = parent_items.iter().find(|i| i.id == pid)
                {
                    parent.label.clone()
                } else {
                    Cow::Borrowed("Menu")
                };
                let open_sub = self.open_stack.get(depth + 1).map(|l| l.menu_id);
                push_menu_semantics(menu_id, label, items, open_sub, &node_bounds, &mut nodes);
            }
        }
        nodes
    }
}

fn scroll_menu_level(
    levels: &mut Vec<OpenMenuLevel>,
    press: &mut PressBehavior,
    depth: usize,
    delta: f64,
    focus: Option<NodeId>,
) -> Vec<Effect> {
    let mut effects = levels[depth].scroll.scroll_by(0.0, delta);
    if effects.is_empty() {
        return effects;
    }
    press.cancel_into(&mut effects);
    if levels.len() > depth + 1 {
        effects.extend(close_levels_deeper_than(levels, depth));
        if let Some(focused) = focus {
            effects.push(Effect::SetFocus(focused));
        }
    }
    effects
}

fn close_levels_deeper_than(open_stack: &mut Vec<OpenMenuLevel>, depth: usize) -> Vec<Effect> {
    let mut eff = Vec::new();
    while open_stack.len() > depth + 1 {
        if let Some(popped) = open_stack.pop() {
            eff.push(Effect::OpenChanged {
                target: popped.menu_id,
                open: false,
            });
        }
    }
    if let Some(lvl) = open_stack.get_mut(depth) {
        lvl.safe_polygon = None;
    }
    eff
}

fn typeahead_index_by<'a>(
    len: usize,
    current: Option<usize>,
    ch: &str,
    label_at: impl Fn(usize) -> &'a str,
) -> Option<usize> {
    if len == 0 || ch.trim().is_empty() || ch.chars().all(char::is_control) {
        return None;
    }
    let needle = ch.to_lowercase();
    let start = current.map_or(0, |c| (c + 1) % len);
    (0..len)
        .map(|off| (start + off) % len)
        .find(|&i| label_at(i).to_lowercase().starts_with(&needle))
}

fn activate_leaf_or_radio(items: &mut [MenuItem], item_idx: usize) -> Vec<Effect> {
    let Some(item) = items.get_mut(item_idx) else {
        return Vec::new();
    };
    let item_id = item.id;
    match &mut item.kind {
        MenuItemKind::Checkbox { checked } => {
            *checked = !*checked;
            vec![
                Effect::CheckedChanged {
                    target: item_id,
                    state: if *checked {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    },
                },
                Effect::RequestRedraw,
            ]
        }
        MenuItemKind::Radio { group, .. } => {
            let grp = *group;
            let mut eff = Vec::new();
            for sibling in items.iter_mut() {
                if let MenuItemKind::Radio {
                    group: sg,
                    selected,
                } = &mut sibling.kind
                    && *sg == grp
                {
                    let next = sibling.id == item_id;
                    if *selected != next {
                        *selected = next;
                        eff.push(Effect::CheckedChanged {
                            target: sibling.id,
                            state: if next {
                                CheckedState::Checked
                            } else {
                                CheckedState::Unchecked
                            },
                        });
                    }
                }
            }
            eff.push(Effect::RequestRedraw);
            eff
        }
        _ => Vec::new(),
    }
}

fn contains_item_or_submenu_recursive(items: &[MenuItem], id: NodeId) -> bool {
    for item in items {
        if item.id == id {
            return true;
        }
        if let MenuItemKind::Submenu {
            submenu_id,
            items: sub,
        } = &item.kind
            && (*submenu_id == id || contains_item_or_submenu_recursive(sub, id))
        {
            return true;
        }
    }
    false
}

fn find_item_recursive(items: &[MenuItem], id: NodeId) -> Option<&MenuItem> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let MenuItemKind::Submenu { items: sub, .. } = &item.kind
            && let Some(found) = find_item_recursive(sub, id)
        {
            return Some(found);
        }
    }
    None
}

fn next_menu_index(items: &[MenuItem], current: Option<usize>, key: &Key) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    match key {
        Key::Home => Some(0),
        Key::End => Some(items.len() - 1),
        Key::ArrowDown => Some(current.map_or(0, |index| (index + 1) % items.len())),
        Key::ArrowUp => Some(current.map_or(items.len() - 1, |index| {
            (index + items.len() - 1) % items.len()
        })),
        _ => current,
    }
}

fn push_menu_semantics(
    menu_id: NodeId,
    menu_label: Cow<'static, str>,
    items: &[MenuItem],
    open_submenu_id: Option<NodeId>,
    node_bounds: &impl Fn(NodeId) -> Rect,
    out: &mut Vec<SemanticsNode>,
) {
    let len = items.len();
    out.push(
        SemanticsNode::new(menu_id, Role::Menu, menu_label)
            .with_bounds(node_bounds(menu_id))
            .with_orientation(Orientation::Vertical)
            .with_set_size(len)
            .with_children(items.iter().flat_map(|item| {
                let popup = match item.kind {
                    MenuItemKind::Submenu { submenu_id, .. } => {
                        open_submenu_id.filter(|id| *id == submenu_id)
                    }
                    _ => None,
                };
                [Some(item.id), popup].into_iter().flatten()
            })),
    );
    for (idx, item) in items.iter().enumerate() {
        out.push(
            item.semantics_node(node_bounds(item.id), open_submenu_id)
                .with_pos_in_set(idx + 1)
                .with_set_size(len),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, SemanticsTree, audit_semantics_tree};

    const ID_TRIGGER: NodeId = NodeId(10);
    const ID_MENU: NodeId = NodeId(20);
    const ID_COPY: NodeId = NodeId(21);
    const ID_PASTE: NodeId = NodeId(22);
    const ID_WRAP: NodeId = NodeId(23);
    const ID_DENSITY: NodeId = NodeId(24);
    const ID_SUBMENU: NodeId = NodeId(30);
    const ID_COMPACT: NodeId = NodeId(31);
    const ID_COMFORTABLE: NodeId = NodeId(32);

    fn sample_region() -> Rect {
        Rect {
            x: 40.0,
            y: 60.0,
            width: 300.0,
            height: 160.0,
        }
    }

    fn sample_menu() -> ContextMenu {
        ContextMenu::new(
            ID_MENU,
            [
                MenuItem::action(ID_COPY, "Copy"),
                MenuItem::action(ID_PASTE, "Paste").with_disabled(true),
                MenuItem::checkbox(ID_WRAP, "Word wrap", true),
                MenuItem::submenu(
                    ID_DENSITY,
                    ID_SUBMENU,
                    "Density",
                    [
                        MenuItem::radio(ID_COMPACT, "Compact", 1, true),
                        MenuItem::radio(ID_COMFORTABLE, "Comfortable", 1, false),
                    ],
                ),
            ],
        )
        .with_trigger(ID_TRIGGER)
    }

    fn audit_menu(menu: &ContextMenu) -> SemanticsTree {
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(if menu.is_open() {
            menu.focused_item()
        } else if menu.is_trigger_focused() {
            menu.trigger_id()
        } else {
            None
        });
        let mut root_children = vec![ID_TRIGGER];
        tree.push(
            SemanticsNode::new(ID_TRIGGER, Role::Region, "Document canvas")
                .with_bounds(sample_region()),
        );
        root_children.extend(menu.level_menu_id(0));
        for node in menu.semantics_nodes(|_| Rect::default()) {
            tree.push(node);
        }
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Root").with_children(root_children));
        let violations = audit_semantics_tree(&tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        tree
    }

    #[test]
    fn shift_f10_opens_at_center_and_escape_restores_focus_to_trigger() {
        let mut menu = sample_menu();
        let region = sample_region();
        assert_eq!(menu.trigger_id(), Some(ID_TRIGGER));
        assert!(menu.contains(ID_TRIGGER));
        assert!(menu.contains(ID_MENU));
        assert!(menu.contains(ID_SUBMENU));
        assert!(menu.contains(ID_COMFORTABLE));
        assert!(!menu.contains(NodeId(999)));
        let _ = audit_menu(&menu);

        // Shift+F10 when trigger is NOT focused does nothing.
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert!(
            menu.handle_event(
                &InputEvent::KeyDown {
                    key: Key::F10,
                    repeat: false,
                    modifiers: shift,
                },
                region,
            )
            .is_empty()
        );
        assert!(!menu.is_open());

        // Focus trigger, then Shift+F10 opens at center of region.
        let focus_eff = menu.set_trigger_focused(true);
        assert!(focus_eff.contains(&Effect::SetFocus(ID_TRIGGER)));
        assert!(menu.is_trigger_focused());

        let open_eff = menu.handle_event(
            &InputEvent::KeyDown {
                key: Key::F10,
                repeat: false,
                modifiers: shift,
            },
            region,
        );
        assert!(menu.is_open());
        assert!(!menu.is_trigger_focused());
        assert_eq!(
            menu.anchor_point(),
            Point {
                x: region.x + region.width * 0.5,
                y: region.y + region.height * 0.5,
            }
        );
        assert_eq!(menu.focused_item(), Some(ID_COPY));
        assert!(open_eff.contains(&Effect::SetFocus(ID_COPY)));
        assert!(open_eff.contains(&Effect::OpenChanged {
            target: ID_MENU,
            open: true,
        }));
        let _ = audit_menu(&menu);

        // Escape at root menu closes and restores focus to trigger_id.
        let esc_eff = menu.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            region,
        );
        assert!(!menu.is_open());
        assert!(menu.is_trigger_focused());
        assert!(esc_eff.contains(&Effect::SetFocus(ID_TRIGGER)));
        assert!(esc_eff.contains(&Effect::OpenChanged {
            target: ID_MENU,
            open: false,
        }));
    }

    #[test]
    fn right_click_outside_click_menu_bg_and_disabled_item_behavior() {
        let mut menu = sample_menu();
        let region = sample_region();

        // Right-click outside region is ignored.
        assert!(
            menu.handle_event(
                &InputEvent::PointerDown {
                    position: Point { x: 10.0, y: 10.0 },
                    button: PointerButton::Secondary,
                    target: None,
                },
                region,
            )
            .is_empty()
        );
        assert!(!menu.is_open());

        // Right-click inside region opens at pointer.
        let click_pos = Point { x: 120.0, y: 100.0 };
        let eff = menu.handle_event(
            &InputEvent::PointerDown {
                position: click_pos,
                button: PointerButton::Secondary,
                target: Some(ID_TRIGGER),
            },
            region,
        );
        assert!(menu.is_open());
        assert_eq!(menu.anchor_point(), click_pos);
        assert!(eff.contains(&Effect::SetFocus(ID_COPY)));

        // Clicking menu background keeps menu open.
        assert!(
            menu.handle_event(
                &InputEvent::PointerDown {
                    position: click_pos,
                    button: PointerButton::Primary,
                    target: Some(ID_MENU),
                },
                region,
            )
            .is_empty()
        );
        assert!(menu.is_open());
        assert_eq!(menu.focused_item(), Some(ID_COPY));

        // Clicking disabled item keeps menu open and does not move focus.
        assert!(
            menu.handle_event(
                &InputEvent::PointerDown {
                    position: click_pos,
                    button: PointerButton::Primary,
                    target: Some(ID_PASTE),
                },
                region,
            )
            .is_empty()
        );
        assert!(menu.is_open());
        assert_eq!(menu.focused_item(), Some(ID_COPY));

        // Clicking outside closes without restoring focus to trigger.
        let outside_eff = menu.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 5.0, y: 5.0 },
                button: PointerButton::Primary,
                target: None,
            },
            region,
        );
        assert!(!menu.is_open());
        assert!(!menu.is_trigger_focused());
        assert!(!outside_eff.contains(&Effect::SetFocus(ID_TRIGGER)));
        assert!(outside_eff.contains(&Effect::ClearFocus));
    }

    #[test]
    fn checkbox_radio_submenu_navigation_typeahead_tab_and_modifiers() {
        let mut menu = sample_menu();
        let region = sample_region();
        menu.open_at(Point { x: 100.0, y: 100.0 });
        assert_eq!(menu.open_depth(), 1);
        assert_eq!(menu.level_menu_id(0), Some(ID_MENU));
        assert_eq!(menu.level_parent_item_id(0), None);
        assert_eq!(menu.level_items(0).map(|items| items.len()), Some(4));

        // ArrowDown includes disabled Paste and wraps from Density back to Copy.
        let key = |k: Key| InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        menu.handle_event(&key(Key::ArrowDown), region);
        assert_eq!(menu.focused_item(), Some(ID_PASTE));
        assert!(menu.handle_event(&key(Key::Enter), region).is_empty());
        audit_menu(&menu);
        menu.handle_event(&key(Key::ArrowDown), region);
        assert_eq!(menu.focused_item(), Some(ID_WRAP));
        menu.handle_event(&key(Key::ArrowDown), region);
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));
        menu.handle_event(&key(Key::ArrowDown), region);
        assert_eq!(menu.focused_item(), Some(ID_COPY));

        // End -> Density, Home -> Copy.
        menu.handle_event(&key(Key::End), region);
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));
        menu.handle_event(&key(Key::Home), region);
        assert_eq!(menu.focused_item(), Some(ID_COPY));

        // Typeahead "w" jumps to Word wrap, Space toggles checkbox to false.
        menu.handle_event(&key(Key::Character("w".into())), region);
        assert_eq!(menu.focused_item(), Some(ID_WRAP));
        let toggle_eff = menu.handle_event(&key(Key::Space), region);
        assert_eq!(menu.item_checked(ID_WRAP), Some(false));
        assert!(toggle_eff.contains(&Effect::CheckedChanged {
            target: ID_WRAP,
            state: CheckedState::Unchecked,
        }));
        assert!(menu.is_open());

        // Typeahead "d" jumps to Density; Ctrl/Alt/Meta modifiers are ignored.
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert!(
            menu.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Escape,
                    repeat: false,
                    modifiers: ctrl,
                },
                region,
            )
            .is_empty()
        );
        menu.handle_event(&key(Key::Character("D".into())), region);
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));

        // ArrowRight opens Density submenu and focuses Compact (31).
        let sub_eff = menu.handle_event(&key(Key::ArrowRight), region);
        assert_eq!(menu.open_depth(), 2);
        assert_eq!(menu.open_menu_ids(), vec![ID_MENU, ID_SUBMENU]);
        assert_eq!(menu.level_parent_item_id(1), Some(ID_DENSITY));
        assert_eq!(menu.level_focused_item(0), Some(ID_DENSITY));
        assert_eq!(menu.focused_item(), Some(ID_COMPACT));
        assert!(sub_eff.contains(&Effect::SetFocus(ID_COMPACT)));

        let open_sem = audit_menu(&menu);
        let density_sem = open_sem.find(ID_DENSITY).unwrap();
        assert_eq!(density_sem.expanded, Some(true));
        assert_eq!(density_sem.controls, [ID_SUBMENU]);

        // ArrowDown -> Comfortable (32), Space selects it exclusively.
        menu.handle_event(&key(Key::ArrowDown), region);
        assert_eq!(menu.focused_item(), Some(ID_COMFORTABLE));
        let radio_eff = menu.handle_event(&key(Key::Space), region);
        assert_eq!(menu.item_checked(ID_COMPACT), Some(false));
        assert_eq!(menu.item_checked(ID_COMFORTABLE), Some(true));
        assert!(radio_eff.contains(&Effect::CheckedChanged {
            target: ID_COMPACT,
            state: CheckedState::Unchecked,
        }));
        assert!(radio_eff.contains(&Effect::CheckedChanged {
            target: ID_COMFORTABLE,
            state: CheckedState::Checked,
        }));

        // ArrowLeft closes submenu and restores focus to parent Density.
        let left_eff = menu.handle_event(&key(Key::ArrowLeft), region);
        assert_eq!(menu.open_depth(), 1);
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));
        assert!(left_eff.contains(&Effect::SetFocus(ID_DENSITY)));

        // Reopen submenu, then Escape pops submenu back to Density.
        menu.handle_event(&key(Key::ArrowRight), region);
        assert_eq!(menu.open_depth(), 2);
        let esc_sub = menu.handle_event(&key(Key::Escape), region);
        assert_eq!(menu.open_depth(), 1);
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));
        assert!(esc_sub.contains(&Effect::SetFocus(ID_DENSITY)));

        // Tab closes menu without restoring focus.
        let tab_eff = menu.handle_event(&key(Key::Tab), region);
        assert!(!menu.is_open());
        assert!(!menu.is_trigger_focused());
        assert!(tab_eff.contains(&Effect::ClearFocus));
    }

    #[test]
    fn semantic_actions_and_window_blur() {
        let mut menu = sample_menu();
        let region = sample_region();

        // SemanticAction::Focus on trigger focuses it, then Shift+F10 opens.
        let f_eff = menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_TRIGGER,
                action: SemanticAction::Focus,
            },
            region,
        );
        assert!(menu.is_trigger_focused());
        assert!(f_eff.contains(&Effect::SetFocus(ID_TRIGGER)));

        menu.handle_event(
            &InputEvent::KeyDown {
                key: Key::F10,
                repeat: false,
                modifiers: Modifiers {
                    shift: true,
                    ..Default::default()
                },
            },
            region,
        );
        assert!(menu.is_open());

        let focus = menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_PASTE,
                action: SemanticAction::Focus,
            },
            region,
        );
        assert!(focus.contains(&Effect::SetFocus(ID_PASTE)));
        assert_eq!(menu.focused_item(), Some(ID_PASTE));
        let click = menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_PASTE,
                action: SemanticAction::Click,
            },
            region,
        );
        assert!(click.is_empty());
        assert!(menu.is_open());
        audit_menu(&menu);

        menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_DENSITY,
                action: SemanticAction::Focus,
            },
            region,
        );
        assert_eq!(menu.focused_item(), Some(ID_DENSITY));

        // SemanticAction::Click on Submenu opens submenu.
        menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_DENSITY,
                action: SemanticAction::Click,
            },
            region,
        );
        assert_eq!(menu.open_depth(), 2);

        // SemanticAction::Focus on root item closes deeper submenu cleanly.
        let focus_root = menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_COPY,
                action: SemanticAction::Focus,
            },
            region,
        );
        assert_eq!(menu.open_depth(), 1);
        assert_eq!(menu.focused_item(), Some(ID_COPY));
        assert!(focus_root.contains(&Effect::OpenChanged {
            target: ID_SUBMENU,
            open: false,
        }));

        // WindowFocused(false) closes without restoring focus.
        let blur = menu.handle_event(&InputEvent::WindowFocused(false), region);
        assert!(!menu.is_open());
        assert!(!menu.is_trigger_focused());
        assert!(blur.contains(&Effect::ClearFocus));

        // Reopen and SemanticAction::Click on Copy activates, closes, and restores focus.
        menu.open_at(Point { x: 80.0, y: 80.0 });
        let click = menu.handle_event(
            &InputEvent::SemanticAction {
                target: ID_COPY,
                action: SemanticAction::Click,
            },
            region,
        );
        assert!(!menu.is_open());
        assert!(menu.is_trigger_focused());
        assert!(click.contains(&Effect::Activated(ID_COPY)));
        assert!(click.contains(&Effect::SetFocus(ID_TRIGGER)));
    }

    const ID_BAR: NodeId = NodeId(100);
    const ID_TR_FILE: NodeId = NodeId(101);
    const ID_TR_DISABLED: NodeId = NodeId(102);
    const ID_TR_EDIT: NodeId = NodeId(103);
    const ID_TR_VIEW: NodeId = NodeId(104);
    const ID_M_FILE: NodeId = NodeId(111);
    const ID_M_DISABLED: NodeId = NodeId(112);
    const ID_M_EDIT: NodeId = NodeId(113);
    const ID_M_VIEW: NodeId = NodeId(114);
    const ID_M_ZOOM: NodeId = NodeId(120);

    const ID_F_NEW: NodeId = NodeId(131);
    const ID_F_SAVE: NodeId = NodeId(132);
    const ID_F_REVERT: NodeId = NodeId(133);
    const ID_E_UNDO: NodeId = NodeId(141);
    const ID_E_WRAP: NodeId = NodeId(142);
    const ID_V_ZOOM: NodeId = NodeId(151);
    const ID_V_RESET: NodeId = NodeId(152);
    const ID_Z_90: NodeId = NodeId(161);
    const ID_Z_100: NodeId = NodeId(162);
    const ID_Z_125: NodeId = NodeId(163);

    fn sample_menubar() -> MenuBar {
        MenuBar::new(
            ID_BAR,
            [
                MenuBarEntry {
                    trigger_id: ID_TR_FILE,
                    menu_id: ID_M_FILE,
                    label: "File".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action(ID_F_NEW, "New file"),
                        MenuItem::action(ID_F_SAVE, "Save"),
                        MenuItem::action(ID_F_REVERT, "Revert").with_disabled(true),
                    ],
                },
                MenuBarEntry {
                    trigger_id: ID_TR_DISABLED,
                    menu_id: ID_M_DISABLED,
                    label: "Disabled".into(),
                    disabled: true,
                    items: vec![MenuItem::action(NodeId(199), "Never")],
                },
                MenuBarEntry {
                    trigger_id: ID_TR_EDIT,
                    menu_id: ID_M_EDIT,
                    label: "Edit".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action(ID_E_UNDO, "Undo"),
                        MenuItem::checkbox(ID_E_WRAP, "Word wrap", true),
                    ],
                },
                MenuBarEntry {
                    trigger_id: ID_TR_VIEW,
                    menu_id: ID_M_VIEW,
                    label: "View".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::submenu(
                            ID_V_ZOOM,
                            ID_M_ZOOM,
                            "Zoom",
                            [
                                MenuItem::radio(ID_Z_90, "90%", 1, false),
                                MenuItem::radio(ID_Z_100, "100%", 1, true),
                                MenuItem::radio(ID_Z_125, "125%", 1, false),
                            ],
                        ),
                        MenuItem::action(ID_V_RESET, "Reset layout"),
                    ],
                },
            ],
        )
    }

    fn audit_menubar(bar: &MenuBar, focused: Option<NodeId>) -> SemanticsTree {
        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(focused);
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Root").with_children([bar.id()]));
        for node in bar.semantics_nodes("Workspace menu bar", Rect::default(), |_| Rect::default())
        {
            tree.push(node);
        }
        let violations = audit_semantics_tree(&tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        tree
    }

    #[test]
    fn menubar_horizontal_navigation_typeahead_and_open_last() {
        let mut bar = sample_menubar();
        assert_eq!(bar.entries().len(), 4);
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_FILE));
        assert_eq!(bar.active_trigger_id(), None);
        assert_eq!(bar.open_depth(), 0);
        assert!(bar.contains(ID_BAR));
        assert!(bar.contains(ID_TR_DISABLED));
        assert!(bar.contains(ID_M_ZOOM));
        assert!(bar.contains(ID_Z_125));
        assert!(!bar.contains(NodeId(999)));

        let closed_sem = audit_menubar(&bar, bar.focused_entry_id());
        let file_sem = closed_sem.find(ID_TR_FILE).unwrap();
        assert_eq!(file_sem.pos_in_set, Some(1));
        assert_eq!(file_sem.set_size, Some(4));
        assert_eq!(file_sem.expanded, Some(false));
        assert!(file_sem.controls.is_empty());

        let key = |k: Key| InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers: Modifiers::default(),
        };

        // ArrowRight focuses the disabled entry, then moves to Edit, View, and File.
        bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_DISABLED));
        assert!(bar.handle_event(&key(Key::Enter)).is_empty());
        audit_menubar(&bar, bar.focused_entry_id());
        bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_EDIT));
        bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_VIEW));
        bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_FILE));

        // ArrowLeft wraps backward -> View -> Edit.
        bar.handle_event(&key(Key::ArrowLeft));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_VIEW));
        bar.handle_event(&key(Key::ArrowLeft));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_EDIT));

        // End -> View, Home -> File, typeahead "e" -> Edit, "v" -> View.
        bar.handle_event(&key(Key::End));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_VIEW));
        bar.handle_event(&key(Key::Home));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_FILE));
        bar.handle_event(&key(Key::Character("e".into())));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_EDIT));
        assert!(!bar.is_open());

        // ArrowUp opens Edit at its LAST enabled item (Word wrap).
        let up_eff = bar.handle_event(&key(Key::ArrowUp));
        assert!(bar.is_open());
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_EDIT));
        assert_eq!(bar.focused_item_id(), Some(ID_E_WRAP));
        assert!(up_eff.contains(&Effect::SetFocus(ID_E_WRAP)));
        let open_sem = audit_menubar(&bar, bar.focused_item_id());
        assert_eq!(open_sem.find(ID_M_EDIT).unwrap().label, "Edit");
        assert_eq!(open_sem.find(ID_TR_EDIT).unwrap().controls, [ID_M_EDIT]);
    }

    #[test]
    fn menubar_cross_entry_hover_switch_escape_tab_and_pointer_guards() {
        let mut bar = sample_menubar();
        let key = |k: Key| InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers: Modifiers::default(),
        };

        // Clicking disabled trigger while closed keeps menu closed.
        assert!(
            bar.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(ID_TR_DISABLED),
            })
            .is_empty()
        );
        assert!(!bar.is_open());

        // Open File via ArrowDown.
        bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.open_menu_ids(), vec![ID_M_FILE]);
        assert_eq!(bar.focused_item_id(), Some(ID_F_NEW));

        // Clicking bar background, menu background, disabled trigger, or disabled item keeps menu open.
        for target in [ID_BAR, ID_M_FILE, ID_TR_DISABLED, ID_F_REVERT] {
            assert!(
                bar.handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(target),
                })
                .is_empty()
            );
            assert!(bar.is_open());
            assert_eq!(bar.focused_item_id(), Some(ID_F_NEW));
        }

        // ArrowDown focuses disabled Revert before wrapping back to New file.
        bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.focused_item_id(), Some(ID_F_SAVE));
        bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.focused_item_id(), Some(ID_F_REVERT));
        bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.focused_item_id(), Some(ID_F_NEW));

        // ArrowRight lands on the disabled header before opening Edit on the next ArrowDown.
        let switch_eff = bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_DISABLED));
        assert!(!bar.is_open());
        assert!(switch_eff.contains(&Effect::OpenChanged {
            target: ID_M_FILE,
            open: false,
        }));
        bar.handle_event(&key(Key::ArrowRight));
        let switch_eff = bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_EDIT));
        assert_eq!(bar.focused_item_id(), Some(ID_E_UNDO));
        assert!(switch_eff.contains(&Effect::OpenChanged {
            target: ID_M_EDIT,
            open: true,
        }));
        bar.handle_event(&key(Key::ArrowLeft));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_DISABLED));
        bar.handle_event(&key(Key::ArrowLeft));
        bar.handle_event(&key(Key::ArrowDown));
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_FILE));

        // Hovering View while open switches immediately to View; hovering disabled does nothing.
        assert!(
            bar.handle_event(&InputEvent::PointerMoved {
                position: Point::default(),
                target: Some(ID_TR_DISABLED),
            })
            .is_empty()
        );
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_FILE));
        bar.handle_event(&InputEvent::PointerMoved {
            position: Point::default(),
            target: Some(ID_TR_VIEW),
        });
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_VIEW));
        assert_eq!(bar.focused_item_id(), Some(ID_V_ZOOM));

        // Typeahead "r" jumps to Reset layout, "z" back to Zoom, ArrowRight opens Zoom submenu.
        bar.handle_event(&key(Key::Character("r".into())));
        assert_eq!(bar.focused_item_id(), Some(ID_V_RESET));
        bar.handle_event(&key(Key::Character("z".into())));
        assert_eq!(bar.focused_item_id(), Some(ID_V_ZOOM));
        bar.handle_event(&key(Key::ArrowRight));
        assert_eq!(bar.open_depth(), 2);
        assert_eq!(bar.level_menu_id(1), Some(ID_M_ZOOM));
        assert_eq!(bar.level_parent_item_id(1), Some(ID_V_ZOOM));
        assert_eq!(bar.level_items(1).map(|i| i.len()), Some(3));
        assert_eq!(bar.level_focused_item(0), Some(ID_V_ZOOM));
        assert_eq!(bar.level_focused_item(1), Some(ID_Z_90));

        let sub_sem = audit_menubar(&bar, bar.focused_item_id());
        assert_eq!(sub_sem.find(ID_M_VIEW).unwrap().label, "View");
        assert_eq!(sub_sem.find(ID_M_ZOOM).unwrap().label, "Zoom");
        assert_eq!(sub_sem.find(ID_V_ZOOM).unwrap().expanded, Some(true));
        assert_eq!(sub_sem.find(ID_V_ZOOM).unwrap().controls, [ID_M_ZOOM]);

        // Modifier chord is ignored.
        assert!(
            bar.handle_event(&InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            })
            .is_empty()
        );
        assert_eq!(bar.open_depth(), 2);

        // Escape steps back from submenu -> root -> trigger.
        let esc_sub = bar.handle_event(&key(Key::Escape));
        assert_eq!(bar.open_depth(), 1);
        assert_eq!(bar.focused_item_id(), Some(ID_V_ZOOM));
        assert!(esc_sub.contains(&Effect::SetFocus(ID_V_ZOOM)));

        let esc_root = bar.handle_event(&key(Key::Escape));
        assert!(!bar.is_open());
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_VIEW));
        assert!(esc_root.contains(&Effect::SetFocus(ID_TR_VIEW)));

        // Tab while open closes without restoring focus.
        bar.handle_event(&key(Key::ArrowDown));
        assert!(bar.is_open());
        let tab_eff = bar.handle_event(&key(Key::Tab));
        assert!(!bar.is_open());
        assert!(tab_eff.contains(&Effect::ClearFocus));
    }

    #[test]
    fn menubar_semantic_actions_focus_sync_and_dropdown_positioning() {
        let mut bar = sample_menubar();

        // SemanticAction::Focus focuses Edit; SemanticAction::Click toggles open & closed.
        let focus_eff = bar.handle_event(&InputEvent::SemanticAction {
            target: ID_TR_EDIT,
            action: SemanticAction::Focus,
        });
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_EDIT));
        assert!(focus_eff.contains(&Effect::SetFocus(ID_TR_EDIT)));

        bar.handle_event(&InputEvent::SemanticAction {
            target: ID_TR_EDIT,
            action: SemanticAction::Click,
        });
        assert!(bar.is_open());
        assert_eq!(bar.active_trigger_id(), Some(ID_TR_EDIT));

        bar.handle_event(&InputEvent::SemanticAction {
            target: ID_TR_EDIT,
            action: SemanticAction::Click,
        });
        assert!(!bar.is_open());

        // Reopen View + Zoom, SemanticAction::Focus on Reset layout trims submenu.
        bar.handle_event(&InputEvent::SemanticAction {
            target: ID_TR_VIEW,
            action: SemanticAction::Click,
        });
        bar.handle_event(&InputEvent::SemanticAction {
            target: ID_V_ZOOM,
            action: SemanticAction::Click,
        });
        assert_eq!(bar.open_depth(), 2);

        let trim_eff = bar.handle_event(&InputEvent::SemanticAction {
            target: ID_V_RESET,
            action: SemanticAction::Focus,
        });
        assert_eq!(bar.open_depth(), 1);
        assert_eq!(bar.focused_item_id(), Some(ID_V_RESET));
        assert!(trim_eff.contains(&Effect::OpenChanged {
            target: ID_M_ZOOM,
            open: false,
        }));

        // SemanticAction::Click on Reset layout activates, closes, and restores focus to View.
        let act_eff = bar.handle_event(&InputEvent::SemanticAction {
            target: ID_V_RESET,
            action: SemanticAction::Click,
        });
        assert!(!bar.is_open());
        assert!(act_eff.contains(&Effect::Activated(ID_V_RESET)));
        assert!(act_eff.contains(&Effect::SetFocus(ID_TR_VIEW)));

        // set_focused_entry(None) blurs and closes open dropdown while preserving roving stop.
        bar.handle_event(&InputEvent::SemanticAction {
            target: ID_TR_FILE,
            action: SemanticAction::Click,
        });
        assert!(bar.is_open());
        let blur_eff = bar.set_focused_entry(None);
        assert!(!bar.is_open());
        assert!(blur_eff.contains(&Effect::ClearFocus));
        assert_eq!(bar.focused_entry_id(), Some(ID_TR_FILE));

        // compute_dropdown_rect flips to top when near bottom edge.
        let pos = bar.compute_dropdown_rect(
            Rect {
                x: 40.0,
                y: 520.0,
                width: 60.0,
                height: 32.0,
            },
            Size {
                width: 160.0,
                height: 120.0,
            },
            Size {
                width: 800.0,
                height: 600.0,
            },
        );
        assert!(pos.rect.y + pos.rect.height < 520.0);
    }
}
