//! Primitive `Breadcrumb` chuẩn WAI-ARIA APG Breadcrumb:
//! - A named `Role::Navigation` contains ordered ancestor links and the current page label.
//! - The host can use ordinary sequential focus or forward legacy roving focus keys.
//!
//! Spec: W3C WAI-ARIA APG Breadcrumb Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior, Rect,
    Role, RovingFocus, RovingFocusOptions, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone)]
pub struct BreadcrumbItem {
    pub id: NodeId,
    pub label: Cow<'static, str>,
    pub disabled: bool,
}

impl BreadcrumbItem {
    pub fn semantics_node(&self, current: bool, bounds: Rect) -> SemanticsNode {
        let role = if current { Role::Label } else { Role::Link };
        SemanticsNode::new(self.id, role, self.label.clone())
            .with_bounds(bounds)
            .with_disabled(!current && self.disabled)
    }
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

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.items
            .iter()
            .take(self.items.len().saturating_sub(1))
            .filter(|item| !item.disabled)
            .map(|item| item.id)
    }

    pub fn is_activatable(&self, id: NodeId) -> bool {
        self.tab_order().any(|item| item == id)
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target.filter(|id| self.is_activatable(*id));
        if self.focused() == target {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        self.focus.set_focused_into(target, &mut effects);
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let link = target.filter(|id| self.is_activatable(*id));
                let mut effects = self.set_focused(link);
                self.press.pointer_down_into(*button, link, &mut effects);
                effects
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.meta => match key {
                Key::Enter if !*repeat => {
                    let Some(id) = self.focused() else {
                        return Vec::new();
                    };
                    let mut effects = self.press.cancel();
                    effects.push(Effect::Activated(id));
                    effects.push(Effect::RequestRedraw);
                    effects
                }
                Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    self.focus.handle_key_down_into(key, &mut effects);
                    effects
                }
                _ => Vec::new(),
            },
            InputEvent::SemanticAction { target, action } if self.is_activatable(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut eff = self.press.cancel();
                        self.focus.set_focused_into(Some(*target), &mut eff);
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

    pub fn navigation_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.nav_id, Role::Navigation, label)
            .with_bounds(bounds)
            .with_children(self.items.iter().map(|item| item.id))
    }

    /// Return the landmark followed by its links and the current page label.
    pub fn semantics_nodes(
        &self,
        nav_label: impl Into<Cow<'static, str>>,
        nav_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.items.len() + 1);
        nodes.push(self.navigation_semantics(nav_label, nav_bounds));
        let len = self.items.len();
        for (idx, item) in self.items.iter().enumerate() {
            let is_current = idx + 1 == len;
            nodes.push(item.semantics_node(is_current, item_bounds(item.id)));
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn breadcrumb_only_focuses_and_activates_ancestor_links() {
        let [workspace, examples, models, current] = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
        let mut trail = Breadcrumb::new(
            NodeId(10),
            ["Workspace", "Examples", "Models", "Settings"]
                .into_iter()
                .zip([workspace, examples, models, current])
                .map(|(label, id)| BreadcrumbItem {
                    id,
                    label: label.into(),
                    disabled: id == examples,
                }),
        );
        assert_eq!(trail.tab_order().collect::<Vec<_>>(), [workspace, models]);
        let nodes = trail.semantics_nodes("Breadcrumb", Rect::default(), |_| Rect::default());
        assert_eq!(nodes[0].children, [workspace, examples, models, current]);
        assert_eq!(nodes[1].role, Role::Link);
        assert!(nodes[2].disabled);
        assert_eq!(nodes[4].role, Role::Label);
        let semantic = |target, action| InputEvent::SemanticAction { target, action };
        trail.handle_event(&semantic(workspace, SemanticAction::Focus));
        trail.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Secondary,
            target: Some(models),
        });
        assert_eq!(trail.focused(), Some(workspace));
        assert!(trail.pressed().is_none());
        for id in [examples, current, NodeId(99)] {
            assert!(
                trail
                    .handle_event(&semantic(id, SemanticAction::Focus))
                    .is_empty()
            );
            assert!(
                trail
                    .handle_event(&semantic(id, SemanticAction::Click))
                    .is_empty()
            );
        }

        let key = |key, modifiers, repeat| InputEvent::KeyDown {
            key,
            modifiers,
            repeat,
        };
        trail.handle_event(&key(Key::ArrowRight, Modifiers::default(), false));
        assert_eq!(trail.focused(), Some(models));
        assert!(
            trail
                .handle_event(&key(
                    Key::Enter,
                    Modifiers {
                        ctrl: true,
                        ..Modifiers::default()
                    },
                    false
                ))
                .is_empty()
        );
        assert!(
            trail
                .handle_event(&key(Key::Enter, Modifiers::default(), true))
                .is_empty()
        );
        assert!(
            trail
                .handle_event(&key(Key::Space, Modifiers::default(), false))
                .is_empty()
        );
        assert!(
            trail
                .handle_event(&key(Key::Enter, Modifiers::default(), false))
                .contains(&Effect::Activated(models))
        );
        let down = InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(models),
        };
        let up = InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(models),
        };
        trail.handle_event(&down);
        assert_eq!(trail.pressed(), Some(models));
        trail.set_focused(None);
        assert!(trail.handle_event(&up).is_empty());
        trail.handle_event(&down);
        assert!(trail.handle_event(&up).contains(&Effect::Activated(models)));
    }
}
