//! Primitive `Pagination`: Lắp [`PaginationModel`] + [`PressBehavior`] thành thanh phân trang
//! chuẩn Accessibility (`Role::Navigation` chứa nút `Prev`, các nút trang 1-based, và nút `Next`).
//!
//! Spec: Material Design / Ark UI Pagination + WAI-ARIA Navigation

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PaginationItem, PaginationModel, PointerButton, PressBehavior,
    Rect, Role, SemanticAction, SemanticsNode,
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
    focused: Option<NodeId>,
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
            focused: None,
        }
    }

    pub fn with_options(mut self, sibling_count: usize, boundary_count: usize) -> Self {
        self.model = PaginationModel::with_options(
            self.model.total_pages(),
            self.model.current_page(),
            sibling_count,
            boundary_count,
        );
        self.recover_focus(&mut Vec::new());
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
        let diff = usize::try_from(id.0.checked_sub(self.page_base_id)?).ok()?;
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

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.can_prev()
            .then_some(self.prev_id)
            .into_iter()
            .chain(self.page_buttons())
            .chain(self.can_next().then_some(self.next_id))
    }

    fn page_buttons(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.items().into_iter().filter_map(|item| match item {
            PaginationItem::Page(page) => Some(self.page_node_id(page)),
            PaginationItem::Ellipsis => None,
        })
    }

    pub fn is_visible_target(&self, id: NodeId) -> bool {
        id == self.prev_id || id == self.next_id || self.page_buttons().any(|page| page == id)
    }

    pub const fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target.filter(|id| self.is_enabled_target(*id));
        if self.focused == target {
            return Vec::new();
        }
        self.focused = target;
        let mut effects = self.press.cancel();
        effects.push(target.map_or(Effect::ClearFocus, Effect::SetFocus));
        effects.push(Effect::RequestRedraw);
        effects
    }

    fn recover_focus(&mut self, effects: &mut Vec<Effect>) {
        if self.focused.is_some_and(|id| !self.is_enabled_target(id)) {
            let current =
                (self.current_page() != 0).then(|| self.page_node_id(self.current_page()));
            effects.extend(self.set_focused(current));
        }
    }

    pub fn set_total_pages(&mut self, total_pages: usize) -> Vec<Effect> {
        let changed = self.model.set_total_pages(total_pages);
        let mut effects = Vec::new();
        self.update_after_page_change(changed, &mut effects);
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn update_after_page_change(&mut self, changed: bool, effects: &mut Vec<Effect>) {
        if changed {
            self.press.cancel_into(effects);
            effects.push(Effect::ValueChanged {
                target: self.nav_id,
                value: self.model.current_page() as f64,
            });
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
        }
        self.recover_focus(effects);
    }

    fn activate_node(&mut self, id: NodeId, effects: &mut Vec<Effect>) {
        let changed = if id == self.prev_id {
            self.model.prev_page()
        } else if id == self.next_id {
            self.model.next_page()
        } else {
            self.page_from_node_id(id)
                .is_some_and(|page| self.model.set_page(page))
        };
        self.update_after_page_change(changed, effects);
    }

    fn is_enabled_target(&self, id: NodeId) -> bool {
        if id == self.prev_id {
            return self.model.can_prev();
        }
        if id == self.next_id {
            return self.model.can_next();
        }
        self.is_visible_target(id)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let target = target.filter(|id| self.is_enabled_target(*id));
                effects = self.set_focused(target);
                self.press.pointer_down_into(*button, target, &mut effects);
            }
            InputEvent::PointerUp { button, target, .. } => {
                self.press.pointer_up_into(*button, *target, &mut effects);
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.meta => {
                let changed = match key {
                    Key::ArrowLeft => self.model.prev_page(),
                    Key::ArrowRight => self.model.next_page(),
                    Key::Home => self.model.first_page(),
                    Key::End => self.model.last_page(),
                    Key::Enter | Key::Space => {
                        self.press
                            .key_down_into(key, *repeat, self.focused, &mut effects);
                        false
                    }
                    _ => false,
                };
                self.update_after_page_change(changed, &mut effects);
            }
            InputEvent::KeyUp { key } => self.press.key_up_into(key, &mut effects),
            InputEvent::SemanticAction { target, action } if self.is_enabled_target(*target) => {
                match action {
                    SemanticAction::Focus => return self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        self.press.cancel_into(&mut effects);
                        self.activate_node(*target, &mut effects);
                    }
                    _ => {}
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel_into(&mut effects),
            _ => {}
        }
        if let Some(id) = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        }) && self.is_enabled_target(id)
        {
            self.activate_node(id, &mut effects);
        }
        effects
    }

    fn visible_buttons(&self) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::once(self.prev_id)
            .chain(self.page_buttons())
            .chain(std::iter::once(self.next_id))
    }

    pub fn navigation_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.nav_id, Role::Navigation, label)
            .with_bounds(bounds)
            .with_children(self.visible_buttons())
    }

    fn visible_button_semantics(&self, id: NodeId, bounds: Rect) -> SemanticsNode {
        let (label, disabled, current): (Cow<'static, str>, _, _) = if id == self.prev_id {
            ("Previous page".into(), !self.can_prev(), false)
        } else if id == self.next_id {
            ("Next page".into(), !self.can_next(), false)
        } else {
            let page = self.page_from_node_id(id).unwrap_or_default();
            (
                format!("Page {page}").into(),
                false,
                page == self.current_page(),
            )
        };
        SemanticsNode::new(id, Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(disabled)
            .with_current_page(current)
    }

    pub fn button_semantics(&self, id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        self.is_visible_target(id)
            .then(|| self.visible_button_semantics(id, bounds))
    }

    pub fn semantics_nodes(
        &self,
        nav_label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        node_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let nav = self.navigation_semantics(nav_label, nav_bounds);
        let mut nodes = Vec::with_capacity(nav.children.len() + 1);
        nodes.extend(
            nav.children
                .iter()
                .map(|&id| self.visible_button_semantics(id, node_bounds(id))),
        );
        nodes.insert(0, nav);
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn pagination_ignores_hidden_buttons_and_recovers_invalid_focus() {
        let [nav, prev, next] = [NodeId(1), NodeId(2), NodeId(3)];
        let mut pagination = Pagination::new(nav, prev, next, 20, 12, 6).with_options(0, 1);
        let [first, hidden, current, last] =
            [1, 5, 6, 12].map(|page| pagination.page_node_id(page));
        assert_eq!(
            pagination.tab_order().collect::<Vec<_>>(),
            [prev, first, current, last, next]
        );
        let semantic = |target, action| InputEvent::SemanticAction { target, action };
        let down = |target| InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(target),
        };
        let up = |target| InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(target),
        };
        for id in [nav, hidden] {
            assert!(pagination.handle_event(&down(id)).is_empty());
            assert!(pagination.handle_event(&up(id)).is_empty());
            assert!(
                pagination
                    .handle_event(&semantic(id, SemanticAction::Focus))
                    .is_empty()
            );
            assert!(
                pagination
                    .handle_event(&semantic(id, SemanticAction::Click))
                    .is_empty()
            );
        }
        assert_eq!(pagination.current_page(), 6);
        assert!(
            pagination
                .button_semantics(hidden, Rect::default())
                .is_none()
        );
        let node = pagination
            .button_semantics(current, Rect::default())
            .unwrap();
        assert!(node.current_page && node.selected.is_none() && node.pressed.is_none());

        pagination.handle_event(&down(next));
        assert!(
            pagination
                .handle_event(&up(first))
                .iter()
                .all(|e| !matches!(e, Effect::Activated(_)))
        );
        assert_eq!(pagination.focused(), Some(next));
        let key = |key| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        pagination.handle_event(&key(Key::Space));
        pagination.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert_eq!(pagination.current_page(), 7);
        assert_eq!(pagination.focused(), Some(next));
        let page_seven = pagination.page_node_id(7);
        pagination.handle_event(&semantic(page_seven, SemanticAction::Focus));
        assert!(
            pagination
                .handle_event(&semantic(last, SemanticAction::Click))
                .contains(&Effect::SetFocus(last))
        );
        assert_eq!(pagination.focused(), Some(last));
        assert!(!pagination.can_next());
        assert!(
            pagination
                .handle_event(&semantic(next, SemanticAction::Focus))
                .is_empty()
        );
        assert!(pagination.set_total_pages(0).contains(&Effect::ClearFocus));
        assert!(pagination.focused().is_none());
        assert!(pagination.tab_order().next().is_none());
    }
}
