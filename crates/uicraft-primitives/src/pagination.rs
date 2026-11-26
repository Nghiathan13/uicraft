//! Primitive `Pagination`: Lắp [`PaginationModel`] + [`PressBehavior`] thành thanh phân trang
//! chuẩn Accessibility (`Role::Navigation` chứa nút `Prev`, các nút trang 1-based, và nút `Next`).
//!
//! Spec: Material Design / Ark UI Pagination + WAI-ARIA Navigation

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PaginationItem, PaginationModel, PressBehavior, Rect, Role,
    SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone)]
pub struct Pagination {
    nav_id: NodeId,
    prev_id: NodeId,
    next_id: NodeId,
    /// `NodeId` cơ sở cho các nút trang: trang `p` có `NodeId(page_base_id + p as u64)`.
    page_base_id: u64,
    model: PaginationModel,
    press: PressBehavior,
}

impl Pagination {
    pub fn new(
        nav_id: NodeId,
        prev_id: NodeId,
        next_id: NodeId,
        page_base_id: u64,
        total_pages: usize,
        initial_page: usize,
    ) -> Self {
        Self {
            nav_id,
            prev_id,
            next_id,
            page_base_id,
            model: PaginationModel::new(total_pages, initial_page),
            press: PressBehavior::new(),
        }
    }

    pub fn with_options(mut self, sibling_count: usize, boundary_count: usize) -> Self {
        self.model = PaginationModel::with_options(
            self.model.total_pages(),
            self.model.current_page(),
            sibling_count,
            boundary_count,
        );
        self
    }

    pub const fn id(&self) -> NodeId {
        self.nav_id
    }

    pub const fn prev_id(&self) -> NodeId {
        self.prev_id
    }

    pub const fn next_id(&self) -> NodeId {
        self.next_id
    }

    pub const fn page_node_id(&self, page: usize) -> NodeId {
        NodeId(self.page_base_id.saturating_add(page as u64))
    }

    pub fn page_from_node_id(&self, id: NodeId) -> Option<usize> {
        let diff = id.0.checked_sub(self.page_base_id)? as usize;
        (1..=self.model.total_pages())
            .contains(&diff)
            .then_some(diff)
    }

    pub const fn current_page(&self) -> usize {
        self.model.current_page()
    }

    pub const fn total_pages(&self) -> usize {
        self.model.total_pages()
    }

    pub const fn can_prev(&self) -> bool {
        self.model.can_prev()
    }

    pub const fn can_next(&self) -> bool {
        self.model.can_next()
    }

    pub fn items(&self) -> Vec<PaginationItem> {
        self.model.items()
    }

    pub fn set_total_pages(&mut self, total_pages: usize) -> Vec<Effect> {
        if self.model.set_total_pages(total_pages) {
            self.emit_page_changed()
        } else {
            vec![Effect::RequestRedraw]
        }
    }

    fn emit_page_changed(&self) -> Vec<Effect> {
        vec![
            Effect::ValueChanged {
                target: self.nav_id,
                value: self.model.current_page() as f64,
            },
            Effect::RequestRedraw,
        ]
    }

    fn activate_node(&mut self, id: NodeId) -> Vec<Effect> {
        if id == self.prev_id {
            if self.model.prev_page() {
                return self.emit_page_changed();
            }
            return Vec::new();
        }
        if id == self.next_id {
            if self.model.next_page() {
                return self.emit_page_changed();
            }
            return Vec::new();
        }
        if let Some(page) = self.page_from_node_id(id)
            && self.model.set_page(page)
        {
            return self.emit_page_changed();
        }
        Vec::new()
    }

    fn is_enabled_target(&self, id: NodeId) -> bool {
        if id == self.prev_id {
            return self.model.can_prev();
        }
        if id == self.next_id {
            return self.model.can_next();
        }
        self.page_from_node_id(id).is_some()
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                if let Some(id) = *target
                    && self.is_enabled_target(id)
                {
                    return self.press.pointer_down(*button, Some(id));
                }
                Vec::new()
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut eff = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && eff.contains(&Effect::Activated(id))
                {
                    eff.extend(self.activate_node(id));
                }
                eff
            }
            InputEvent::KeyDown { key, .. } => {
                let changed = match key {
                    Key::ArrowLeft => self.model.prev_page(),
                    Key::ArrowRight => self.model.next_page(),
                    Key::Home => self.model.first_page(),
                    Key::End => self.model.last_page(),
                    _ => false,
                };
                if changed {
                    self.emit_page_changed()
                } else {
                    Vec::new()
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if matches!(action, SemanticAction::Click) && self.is_enabled_target(*target) {
                    self.activate_node(*target)
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA (`Role::Navigation` chứa nút `Previous`, các trang hiện thị, `Next`).
    pub fn semantics_nodes(
        &self,
        nav_label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        node_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let items = self.model.items();
        let mut child_ids = Vec::with_capacity(items.len() + 2);
        child_ids.push(self.prev_id);
        for item in &items {
            if let PaginationItem::Page(p) = *item {
                child_ids.push(self.page_node_id(p));
            }
        }
        child_ids.push(self.next_id);

        let mut nodes = Vec::with_capacity(child_ids.len() + 1);
        nodes.push(
            SemanticsNode::new(self.nav_id, Role::Navigation, nav_label)
                .with_bounds(nav_bounds)
                .with_children(child_ids),
        );
        nodes.push(
            SemanticsNode::new(self.prev_id, Role::Button, "Previous Page")
                .with_bounds(node_bounds(self.prev_id))
                .with_disabled(!self.model.can_prev()),
        );
        for item in items {
            if let PaginationItem::Page(p) = item {
                let id = self.page_node_id(p);
                let mut node = SemanticsNode::new(id, Role::Button, format!("Page {p}"))
                    .with_bounds(node_bounds(id));
                if p == self.model.current_page() {
                    node = node.with_pressed(uicraft_behaviors::CheckedState::Checked);
                }
                nodes.push(node);
            }
        }
        nodes.push(
            SemanticsNode::new(self.next_id, Role::Button, "Next Page")
                .with_bounds(node_bounds(self.next_id))
                .with_disabled(!self.model.can_next()),
        );
        nodes
    }
}
