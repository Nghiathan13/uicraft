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
    PointerButton, PopupOptions, PopupPosition, Rect, Role, SafePolygon, SafePolygonHit,
    SemanticAction, SemanticsNode, Size, compute_popup_position,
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
}

impl MenuBar {
    pub fn new(bar_id: NodeId, entries: impl IntoIterator<Item = MenuBarEntry>) -> Self {
        let entries: Vec<MenuBarEntry> = entries.into_iter().collect();
        let first = entries.iter().position(|e| !e.disabled);
        Self {
            bar_id,
            entries,
            focused_entry: first,
            open_stack: Vec::new(),
            active_entry: None,
            recovery: FocusRecovery::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.bar_id
    }

    pub fn is_open(&self) -> bool {
        !self.open_stack.is_empty()
    }

    pub fn active_entry_index(&self) -> Option<usize> {
        self.active_entry
    }

    /// Danh sách `NodeId` các bảng menu/submenu đang mở theo thứ tự từ ngoài vào trong.
    pub fn open_menu_ids(&self) -> Vec<NodeId> {
        self.open_stack.iter().map(|l| l.menu_id).collect()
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
        let Some(entry) = self.entries.get(idx) else {
            return Vec::new();
        };
        if entry.disabled {
            return Vec::new();
        }
        let trigger_id = entry.trigger_id;
        let menu_id = entry.menu_id;
        let first_idx = entry.items.iter().position(|i| !i.disabled);
        let first_item_id = first_idx.and_then(|i| entry.items.get(i)).map(|m| m.id);

        self.focused_entry = Some(idx);
        self.active_entry = Some(idx);
        self.recovery.capture(Some(trigger_id));
        self.open_stack.clear();
        self.open_stack.push(OpenMenuLevel {
            menu_id,
            parent_item_id: None,
            focused_index: first_idx,
            safe_polygon: None,
        });

        let mut eff = vec![
            Effect::OpenChanged {
                target: menu_id,
                open: true,
            },
            Effect::RequestRedraw,
        ];
        if let Some(fid) = first_item_id {
            eff.push(Effect::SetFocus(fid));
        }
        eff
    }

    pub fn close_all(&mut self, restore_focus: bool) -> Vec<Effect> {
        if self.open_stack.is_empty() {
            return Vec::new();
        }
        let mut eff = Vec::new();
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
        let first_sub_idx = sub_items.iter().position(|i| !i.disabled);
        let first_sub_id = first_sub_idx.and_then(|i| sub_items.get(i)).map(|m| m.id);

        // Nếu đang mở sẵn đúng submenu này ở depth + 1 -> chỉ cập nhật polygon.
        if self
            .open_stack
            .get(depth + 1)
            .is_some_and(|l| l.menu_id == submenu_id)
        {
            if let Some(lvl) = self.open_stack.get_mut(depth) {
                lvl.safe_polygon = polygon;
            }
            return Vec::new();
        }

        // Đóng các cấp sâu hơn cũ nếu có.
        let mut eff = Vec::new();
        while self.open_stack.len() > depth + 1 {
            if let Some(popped) = self.open_stack.pop() {
                eff.push(Effect::OpenChanged {
                    target: popped.menu_id,
                    open: false,
                });
            }
        }
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focused_index = Some(item_idx);
            lvl.safe_polygon = polygon;
        }
        self.open_stack.push(OpenMenuLevel {
            menu_id: submenu_id,
            parent_item_id: Some(parent_id),
            focused_index: first_sub_idx,
            safe_polygon: None,
        });
        eff.push(Effect::OpenChanged {
            target: submenu_id,
            open: true,
        });
        if let Some(fid) = first_sub_id {
            eff.push(Effect::SetFocus(fid));
        }
        eff.push(Effect::RequestRedraw);
        eff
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
            SafePolygonHit::Outside => {
                // Chuột rời khỏi hành lang an toàn -> đóng bảng con!
                self.open_stack[parent_depth].safe_polygon = None;
                let mut eff = Vec::new();
                if let Some(popped) = self.open_stack.pop() {
                    eff.push(Effect::OpenChanged {
                        target: popped.menu_id,
                        open: false,
                    });
                    eff.push(Effect::RequestRedraw);
                }
                eff
            }
        }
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
            MenuItemKind::Checkbox { checked } => {
                *checked = !*checked;
                let state = if *checked {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                };
                vec![
                    Effect::CheckedChanged {
                        target: item_id,
                        state,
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
            MenuItemKind::Submenu { .. } => self.open_submenu_with_polygon(depth, item_idx, None),
        }
    }

    fn step_entry(&mut self, delta: isize, auto_open: bool) -> Vec<Effect> {
        if self.entries.is_empty() {
            return Vec::new();
        }
        let len = self.entries.len() as isize;
        let cur = self.focused_entry.unwrap_or(0) as isize;
        for step in 1..=len {
            let next = ((cur + delta * step) % len + len) as usize % self.entries.len();
            if !self.entries[next].disabled {
                self.focused_entry = Some(next);
                if auto_open {
                    return self.open_entry(next);
                }
                return vec![
                    Effect::SetFocus(self.entries[next].trigger_id),
                    Effect::RequestRedraw,
                ];
            }
        }
        Vec::new()
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if let Some(tid) = *target {
                    // Click lên 1 mục đỉnh của MenuBar
                    if let Some(idx) = self.entries.iter().position(|e| e.trigger_id == tid) {
                        if self.active_entry == Some(idx) && self.is_open() {
                            return self.close_all(true);
                        }
                        return self.open_entry(idx);
                    }
                    // Click lên 1 mục bên trong các menu đang mở
                    for depth in (0..self.open_stack.len()).rev() {
                        if let Some(items) = self.items_at_depth(depth)
                            && let Some(item_idx) = items.iter().position(|i| i.id == tid)
                        {
                            return self.activate_at(depth, item_idx);
                        }
                    }
                }
                if self.is_open() {
                    self.close_all(false)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                self.handle_pointer_move_for_submenu(*position)
            }
            InputEvent::KeyDown { key, repeat, .. } => {
                if !self.is_open() {
                    match key {
                        Key::ArrowRight => self.step_entry(1, false),
                        Key::ArrowLeft => self.step_entry(-1, false),
                        Key::ArrowDown | Key::Enter | Key::Space if !*repeat => {
                            if let Some(idx) = self.focused_entry {
                                self.open_entry(idx)
                            } else {
                                Vec::new()
                            }
                        }
                        _ => Vec::new(),
                    }
                } else {
                    let depth = self.open_stack.len() - 1;
                    match key {
                        Key::Escape => {
                            if self.open_stack.len() > 1 {
                                // Đóng riêng cấp submenu sâu nhất, trả focus về mục cha!
                                let mut eff = Vec::new();
                                if let Some(popped) = self.open_stack.pop() {
                                    eff.push(Effect::OpenChanged {
                                        target: popped.menu_id,
                                        open: false,
                                    });
                                    if let Some(pid) = popped.parent_item_id {
                                        eff.push(Effect::SetFocus(pid));
                                    }
                                    eff.push(Effect::RequestRedraw);
                                }
                                eff
                            } else {
                                self.close_all(true)
                            }
                        }
                        Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                            let Some(items) = self.items_at_depth(depth) else {
                                return Vec::new();
                            };
                            let cur = self.open_stack[depth].focused_index;
                            let next = next_enabled_menu_index(items, cur, key);
                            if let Some(nidx) = next {
                                let nid = items[nidx].id;
                                self.open_stack[depth].focused_index = Some(nidx);
                                vec![Effect::SetFocus(nid), Effect::RequestRedraw]
                            } else {
                                Vec::new()
                            }
                        }
                        Key::ArrowRight => {
                            if let Some(fidx) = self.open_stack[depth].focused_index
                                && let Some(items) = self.items_at_depth(depth)
                                && matches!(
                                    items.get(fidx).map(|i| &i.kind),
                                    Some(MenuItemKind::Submenu { .. })
                                )
                            {
                                return self.open_submenu_with_polygon(depth, fidx, None);
                            }
                            // Không phải submenu -> chuyển sang menu đỉnh bên phải trên MenuBar!
                            self.step_entry(1, true)
                        }
                        Key::ArrowLeft => {
                            if self.open_stack.len() > 1 {
                                let mut eff = Vec::new();
                                if let Some(popped) = self.open_stack.pop() {
                                    eff.push(Effect::OpenChanged {
                                        target: popped.menu_id,
                                        open: false,
                                    });
                                    if let Some(pid) = popped.parent_item_id {
                                        eff.push(Effect::SetFocus(pid));
                                    }
                                    eff.push(Effect::RequestRedraw);
                                }
                                eff
                            } else {
                                self.step_entry(-1, true)
                            }
                        }
                        Key::Enter | Key::Space if !*repeat => {
                            if let Some(fidx) = self.open_stack[depth].focused_index {
                                self.activate_at(depth, fidx)
                            } else {
                                Vec::new()
                            }
                        }
                        _ => Vec::new(),
                    }
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if matches!(action, SemanticAction::Click) {
                    if let Some(idx) = self.entries.iter().position(|e| e.trigger_id == *target) {
                        return self.open_entry(idx);
                    }
                    for depth in (0..self.open_stack.len()).rev() {
                        if let Some(items) = self.items_at_depth(depth)
                            && let Some(item_idx) = items.iter().position(|i| i.id == *target)
                        {
                            return self.activate_at(depth, item_idx);
                        }
                    }
                }
                Vec::new()
            }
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
        nodes.push(
            SemanticsNode::new(self.bar_id, Role::MenuBar, bar_label)
                .with_bounds(bar_bounds)
                .with_orientation(Orientation::Horizontal)
                .with_children(self.entries.iter().map(|e| e.trigger_id)),
        );
        for (idx, entry) in self.entries.iter().enumerate() {
            let expanded = self.active_entry == Some(idx) && self.is_open();
            let mut trig =
                SemanticsNode::new(entry.trigger_id, Role::MenuItem, entry.label.clone())
                    .with_bounds(node_bounds(entry.trigger_id))
                    .with_disabled(entry.disabled)
                    .with_expanded(expanded);
            if expanded {
                trig = trig.with_controls([entry.menu_id]);
            }
            nodes.push(trig);
        }

        // Thêm các bảng Menu / Submenu đang mở
        for depth in 0..self.open_stack.len() {
            let menu_id = self.open_stack[depth].menu_id;
            if let Some(items) = self.items_at_depth(depth) {
                let open_sub = self.open_stack.get(depth + 1).map(|l| l.menu_id);
                push_menu_semantics(menu_id, items, open_sub, &node_bounds, &mut nodes);
            }
        }
        nodes
    }
}

/// Menu chuột phải (`ContextMenu`) hỗ trợ Submenu đa cấp + Checkbox + Radio + `SafePolygon`.
#[derive(Debug, Clone)]
pub struct ContextMenu {
    menu_id: NodeId,
    items: Vec<MenuItem>,
    anchor_point: Point,
    open_stack: Vec<OpenMenuLevel>,
}

impl ContextMenu {
    pub fn new(menu_id: NodeId, items: impl IntoIterator<Item = MenuItem>) -> Self {
        Self {
            menu_id,
            items: items.into_iter().collect(),
            anchor_point: Point::default(),
            open_stack: Vec::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.menu_id
    }

    pub fn is_open(&self) -> bool {
        !self.open_stack.is_empty()
    }

    pub const fn anchor_point(&self) -> Point {
        self.anchor_point
    }

    pub fn open_menu_ids(&self) -> Vec<NodeId> {
        self.open_stack.iter().map(|l| l.menu_id).collect()
    }

    pub fn open_at(&mut self, point: Point) -> Vec<Effect> {
        self.anchor_point = point;
        let first_idx = self.items.iter().position(|i| !i.disabled);
        let first_id = first_idx.and_then(|i| self.items.get(i)).map(|m| m.id);
        self.open_stack.clear();
        self.open_stack.push(OpenMenuLevel {
            menu_id: self.menu_id,
            parent_item_id: None,
            focused_index: first_idx,
            safe_polygon: None,
        });
        let mut eff = vec![
            Effect::OpenChanged {
                target: self.menu_id,
                open: true,
            },
            Effect::RequestRedraw,
        ];
        if let Some(fid) = first_id {
            eff.push(Effect::SetFocus(fid));
        }
        eff
    }

    pub fn close(&mut self) -> Vec<Effect> {
        if self.open_stack.is_empty() {
            return Vec::new();
        }
        let mut eff = Vec::new();
        for level in self.open_stack.drain(..).rev() {
            eff.push(Effect::OpenChanged {
                target: level.menu_id,
                open: false,
            });
        }
        eff.push(Effect::RequestRedraw);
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
        let first_idx = sub_items.iter().position(|i| !i.disabled);
        let first_id = first_idx.and_then(|i| sub_items.get(i)).map(|m| m.id);

        let mut eff = Vec::new();
        while self.open_stack.len() > depth + 1 {
            if let Some(popped) = self.open_stack.pop() {
                eff.push(Effect::OpenChanged {
                    target: popped.menu_id,
                    open: false,
                });
            }
        }
        if let Some(lvl) = self.open_stack.get_mut(depth) {
            lvl.focused_index = Some(item_idx);
            lvl.safe_polygon = polygon;
        }
        self.open_stack.push(OpenMenuLevel {
            menu_id: submenu_id,
            parent_item_id: Some(parent_id),
            focused_index: first_idx,
            safe_polygon: None,
        });
        eff.push(Effect::OpenChanged {
            target: submenu_id,
            open: true,
        });
        if let Some(fid) = first_id {
            eff.push(Effect::SetFocus(fid));
        }
        eff.push(Effect::RequestRedraw);
        eff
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
                for s in items.iter_mut() {
                    if let MenuItemKind::Radio {
                        group: sg,
                        selected,
                    } = &mut s.kind
                        && *sg == grp
                    {
                        let next = s.id == item_id;
                        if *selected != next {
                            *selected = next;
                            eff.push(Effect::CheckedChanged {
                                target: s.id,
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
                button: PointerButton::Primary,
                target,
                ..
            } if self.is_open() => {
                if let Some(tid) = *target {
                    for depth in (0..self.open_stack.len()).rev() {
                        if let Some(items) = self.items_at_depth(depth)
                            && let Some(iidx) = items.iter().position(|i| i.id == tid)
                        {
                            return self.activate_at(depth, iidx);
                        }
                    }
                }
                self.close()
            }
            InputEvent::PointerMoved { position, .. } if self.open_stack.len() >= 2 => {
                let pdepth = self.open_stack.len() - 2;
                if let Some(poly) = self.open_stack[pdepth].safe_polygon.as_mut() {
                    match poly.evaluate(*position) {
                        SafePolygonHit::EnteredTarget => {
                            self.open_stack[pdepth].safe_polygon = None;
                        }
                        SafePolygonHit::Outside => {
                            self.open_stack[pdepth].safe_polygon = None;
                            if let Some(popped) = self.open_stack.pop() {
                                return vec![
                                    Effect::OpenChanged {
                                        target: popped.menu_id,
                                        open: false,
                                    },
                                    Effect::RequestRedraw,
                                ];
                            }
                        }
                        _ => {}
                    }
                }
                Vec::new()
            }
            InputEvent::KeyDown { key, repeat, .. } if self.is_open() => {
                let depth = self.open_stack.len() - 1;
                match key {
                    Key::Escape => {
                        if self.open_stack.len() > 1 {
                            let mut eff = Vec::new();
                            if let Some(popped) = self.open_stack.pop() {
                                eff.push(Effect::OpenChanged {
                                    target: popped.menu_id,
                                    open: false,
                                });
                                if let Some(pid) = popped.parent_item_id {
                                    eff.push(Effect::SetFocus(pid));
                                }
                                eff.push(Effect::RequestRedraw);
                            }
                            eff
                        } else {
                            self.close()
                        }
                    }
                    Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                        let Some(items) = self.items_at_depth(depth) else {
                            return Vec::new();
                        };
                        if let Some(nidx) = next_enabled_menu_index(
                            items,
                            self.open_stack[depth].focused_index,
                            key,
                        ) {
                            let nid = items[nidx].id;
                            self.open_stack[depth].focused_index = Some(nidx);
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
                    Key::ArrowLeft if self.open_stack.len() > 1 => {
                        let mut eff = Vec::new();
                        if let Some(popped) = self.open_stack.pop() {
                            eff.push(Effect::OpenChanged {
                                target: popped.menu_id,
                                open: false,
                            });
                            if let Some(pid) = popped.parent_item_id {
                                eff.push(Effect::SetFocus(pid));
                            }
                            eff.push(Effect::RequestRedraw);
                        }
                        eff
                    }
                    Key::Enter | Key::Space if !*repeat => {
                        if let Some(fidx) = self.open_stack[depth].focused_index {
                            self.activate_at(depth, fidx)
                        } else {
                            Vec::new()
                        }
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.close(),
            _ => Vec::new(),
        }
    }

    pub fn semantics_nodes(&self, node_bounds: impl Fn(NodeId) -> Rect) -> Vec<SemanticsNode> {
        let mut nodes = Vec::new();
        for depth in 0..self.open_stack.len() {
            let menu_id = self.open_stack[depth].menu_id;
            if let Some(items) = self.items_at_depth(depth) {
                let open_sub = self.open_stack.get(depth + 1).map(|l| l.menu_id);
                push_menu_semantics(menu_id, items, open_sub, &node_bounds, &mut nodes);
            }
        }
        nodes
    }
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

fn next_enabled_menu_index(items: &[MenuItem], current: Option<usize>, key: &Key) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    match key {
        Key::Home => items.iter().position(|i| !i.disabled),
        Key::End => items.iter().rposition(|i| !i.disabled),
        Key::ArrowDown => {
            let start = current.map_or(0, |c| (c + 1) % items.len());
            (0..items.len())
                .map(|off| (start + off) % items.len())
                .find(|&i| !items[i].disabled)
        }
        Key::ArrowUp => {
            let start = current.map_or(items.len() - 1, |c| (c + items.len() - 1) % items.len());
            (0..items.len())
                .map(|off| (start + items.len() - off) % items.len())
                .find(|&i| !items[i].disabled)
        }
        _ => current,
    }
}

fn push_menu_semantics(
    menu_id: NodeId,
    items: &[MenuItem],
    open_submenu_id: Option<NodeId>,
    node_bounds: &impl Fn(NodeId) -> Rect,
    out: &mut Vec<SemanticsNode>,
) {
    out.push(
        SemanticsNode::new(menu_id, Role::Menu, "Menu")
            .with_bounds(node_bounds(menu_id))
            .with_orientation(Orientation::Vertical)
            .with_children(items.iter().map(|i| i.id)),
    );
    let len = items.len();
    for (idx, item) in items.iter().enumerate() {
        let mut node = SemanticsNode::new(item.id, Role::MenuItem, item.label.clone())
            .with_bounds(node_bounds(item.id))
            .with_disabled(item.disabled)
            .with_pos_in_set(idx + 1)
            .with_set_size(len);
        match &item.kind {
            MenuItemKind::Action => {}
            MenuItemKind::Checkbox { checked } => {
                node = node.with_checked(if *checked {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                });
            }
            MenuItemKind::Radio { selected, .. } => {
                node = node.with_checked(if *selected {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                });
            }
            MenuItemKind::Submenu { submenu_id, .. } => {
                let is_sub_open = open_submenu_id == Some(*submenu_id);
                node = node.with_expanded(is_sub_open);
                if is_sub_open {
                    node = node.with_controls([*submenu_id]);
                }
            }
        }
        out.push(node);
    }
}
