//! Primitive `Breadcrumb` chuẩn WAI-ARIA APG Breadcrumb:
//! - Container `Role::Navigation` chứa chuỗi `Role::Link`.
//! - Điều hướng ngang bằng `RovingFocus`, kích hoạt mục bằng chuột / `Enter` / `SemanticAction::Click`.
//! - Mục cuối (trang hiện tại) được đánh dấu `is_current` và không kích hoạt điều hướng thừa.
//!
//! Spec: W3C WAI-ARIA APG Breadcrumb Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PressBehavior, Rect, Role,
    RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone)]
pub struct BreadcrumbItem {
    pub id: NodeId,
    pub label: Cow<'static, str>,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Breadcrumb {
    nav_id: NodeId,
    items: Vec<BreadcrumbItem>,
    focus: RovingFocus,
    press: PressBehavior,
}

impl Breadcrumb {
    pub fn new(nav_id: NodeId, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        let items: Vec<BreadcrumbItem> = items.into_iter().collect();
        let focus_items = items
            .iter()
            .enumerate()
            .map(|(idx, item)| FocusItem {
                id: item.id,
                disabled: item.disabled || idx + 1 == items.len(),
            })
            .collect();
        Self {
            nav_id,
            items,
            focus: RovingFocus::new(
                focus_items,
                RovingFocusOptions {
                    orientation: Orientation::Horizontal,
                    loop_navigation: false,
                },
            ),
            press: PressBehavior::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.nav_id
    }

    pub fn items(&self) -> &[BreadcrumbItem] {
        &self.items
    }

    pub fn current_item(&self) -> Option<&BreadcrumbItem> {
        self.items.last()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    fn is_activatable(&self, id: NodeId) -> bool {
        let last_id = self.items.last().map(|i| i.id);
        self.items
            .iter()
            .any(|i| i.id == id && !i.disabled && Some(i.id) != last_id)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                if let Some(id) = *target
                    && self.is_activatable(id)
                {
                    let mut eff = self.focus.set_focused(Some(id));
                    eff.extend(self.press.pointer_down(*button, Some(id)));
                    return eff;
                }
                Vec::new()
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown { key, repeat, .. } => {
                if matches!(key, Key::Enter)
                    && !*repeat
                    && let Some(id) = self.focus.focused()
                    && self.is_activatable(id)
                {
                    return vec![Effect::Activated(id), Effect::RequestRedraw];
                }
                self.focus.handle_key_down(key)
            }
            InputEvent::SemanticAction { target, action } if self.is_activatable(*target) => {
                match action {
                    SemanticAction::Focus => self.focus.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut eff = self.focus.set_focused(Some(*target));
                        eff.push(Effect::Activated(*target));
                        eff.push(Effect::RequestRedraw);
                        eff
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA APG (`Role::Navigation` -> các `Role::Link`).
    pub fn semantics_nodes(
        &self,
        nav_label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.items.len() + 1);
        nodes.push(
            SemanticsNode::new(self.nav_id, Role::Navigation, nav_label)
                .with_bounds(nav_bounds)
                .with_children(self.items.iter().map(|i| i.id)),
        );
        let len = self.items.len();
        for (idx, item) in self.items.iter().enumerate() {
            let is_current = idx + 1 == len;
            let mut node = SemanticsNode::new(item.id, Role::Link, item.label.clone())
                .with_bounds(item_bounds(item.id))
                .with_disabled(item.disabled)
                .with_pos_in_set(idx + 1)
                .with_set_size(len);
            if is_current {
                node = node.with_value_text("page");
            }
            nodes.push(node);
        }
        nodes
    }
}
