//! Spec: W3C WAI-ARIA APG Tree View Pattern

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, NodeId, PointerButton, SelectionMode, SelectionModel,
    SemanticAction, TimerId, Timestamp, TreeChecked, TreeCollection, TreeNodeData, Typeahead,
    TypeaheadItem, VisibleTreeRow,
};

#[derive(Debug, Clone)]
pub struct Tree {
    collection: TreeCollection,
    checked: TreeChecked,
    checkable: bool,
    selection: SelectionModel,
    focused: Option<NodeId>,
    typeahead: Typeahead,
}

impl Tree {
    pub fn new(
        nodes: Vec<TreeNodeData>,
        initial_expanded: impl IntoIterator<Item = NodeId>,
        checkable: bool,
        timer_id: TimerId,
    ) -> Self {
        Self {
            collection: TreeCollection::new(nodes, initial_expanded),
            checked: TreeChecked::default(),
            checkable,
            selection: SelectionModel::new(SelectionMode::Single, true),
            focused: None,
            typeahead: Typeahead::new(timer_id, 500),
        }
    }

    pub const fn is_checkable(&self) -> bool {
        self.checkable
    }

    pub fn collection(&self) -> &TreeCollection {
        &self.collection
    }

    pub fn visible_rows(&self) -> Vec<VisibleTreeRow> {
        self.collection.visible_rows()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn selected_id(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn typeahead_query(&self) -> &str {
        self.typeahead.query()
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.collection.find(id).is_some()
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.collection.is_expanded(id)
    }

    pub fn checked_state(&self, id: NodeId) -> CheckedState {
        self.checked.state_of(&self.collection, id)
    }

    /// Single roving tab-stop: focused item if visible & enabled, else selected if visible &
    /// enabled, else the first enabled visible row.
    pub fn focus_stop(&self) -> Option<NodeId> {
        let visible = self.enabled_visible_ids();
        self.focused
            .filter(|id| visible.contains(id))
            .or_else(|| self.selected_id().filter(|id| visible.contains(id)))
            .or_else(|| visible.first().copied())
    }

    /// Synchronize `focused` from the host's focus state without emitting `Effect::SetFocus`.
    pub fn sync_focus(&mut self, target: Option<NodeId>) {
        self.focused = target.filter(|&id| self.is_visible_enabled(id));
    }

    pub fn expand(&mut self, id: NodeId) -> Vec<Effect> {
        if self.collection.find(id).is_none_or(|n| n.disabled) {
            return Vec::new();
        }
        self.collection.expand(id)
    }

    pub fn collapse(&mut self, id: NodeId) -> Vec<Effect> {
        if self.collection.find(id).is_none_or(|n| n.disabled) {
            return Vec::new();
        }
        self.collection.collapse(id)
    }

    pub fn toggle_expand(&mut self, id: NodeId) -> Vec<Effect> {
        if self.collection.find(id).is_none_or(|n| n.disabled) {
            return Vec::new();
        }
        self.collection.toggle_expand(id)
    }

    /// Expand all closed, enabled sibling branches sharing the same `parent` as `id` without moving focus.
    pub fn expand_all_siblings(&mut self, id: NodeId) -> Vec<Effect> {
        let Some(node) = self.collection.find(id) else {
            return Vec::new();
        };
        let parent = node.parent;
        let targets: Vec<NodeId> = self
            .collection
            .children_of(parent)
            .into_iter()
            .filter(|sib| {
                !sib.disabled
                    && self.collection.has_children(sib.id)
                    && !self.collection.is_expanded(sib.id)
            })
            .map(|sib| sib.id)
            .collect();
        let mut effects = Vec::new();
        let mut redraw = false;
        for target in targets {
            for eff in self.collection.expand(target) {
                if eff == Effect::RequestRedraw {
                    redraw = true;
                } else {
                    effects.push(eff);
                }
            }
        }
        if redraw {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn toggle_checked(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.checkable {
            return Vec::new();
        }
        self.checked.toggle(&self.collection, id)
    }

    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        if self.collection.find(id).is_none_or(|n| n.disabled) {
            return Vec::new();
        }
        self.selection.select(id)
    }

    /// 1-based `(pos_in_set, set_size)` among all siblings sharing the same `parent`.
    pub fn sibling_position(&self, id: NodeId) -> Option<(usize, usize)> {
        let node = self.collection.find(id)?;
        let siblings = self.collection.children_of(node.parent);
        let pos = siblings.iter().position(|n| n.id == id)?;
        Some((pos + 1, siblings.len()))
    }

    fn is_visible(&self, id: NodeId) -> bool {
        let Some(mut cur) = self.collection.find(id) else {
            return false;
        };
        let max_steps = self.collection.nodes().len();
        let mut steps = 0;
        while let Some(pid) = cur.parent {
            steps += 1;
            if steps > max_steps || !self.collection.is_expanded(pid) {
                return false;
            }
            let Some(parent) = self.collection.find(pid) else {
                return false;
            };
            cur = parent;
        }
        true
    }

    fn is_visible_enabled(&self, id: NodeId) -> bool {
        self.collection.find(id).is_some_and(|n| !n.disabled) && self.is_visible(id)
    }

    fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        if self.focused == target {
            return Vec::new();
        }
        self.focused = target;
        match target {
            Some(id) => vec![Effect::SetFocus(id), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    fn enabled_visible_ids(&self) -> Vec<NodeId> {
        self.collection
            .visible_rows()
            .into_iter()
            .filter(|r| !r.disabled)
            .map(|r| r.id)
            .collect()
    }

    fn move_vertical(&mut self, delta: isize) -> Vec<Effect> {
        let visible = self.enabled_visible_ids();
        if visible.is_empty() {
            return Vec::new();
        }
        let next = match self
            .focused
            .and_then(|cur| visible.iter().position(|&id| id == cur))
        {
            Some(idx) => {
                let target = (idx as isize + delta).clamp(0, (visible.len() - 1) as isize) as usize;
                visible[target]
            }
            None if delta >= 0 => visible[0],
            None => *visible.last().unwrap(),
        };
        self.set_focused(Some(next))
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        self.handle_event_with_parts(event, now, |_| None, |_| None)
    }

    pub fn handle_event_with_parts(
        &mut self,
        event: &InputEvent,
        now: Timestamp,
        checkbox_for: impl Fn(NodeId) -> Option<NodeId>,
        toggle_for: impl Fn(NodeId) -> Option<NodeId>,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let mut effects = self.typeahead.reset();
                let Some(raw) = *target else {
                    effects.extend(self.set_focused(None));
                    return effects;
                };
                if let Some(item_id) = checkbox_for(raw) {
                    if self.is_visible_enabled(item_id) {
                        effects.extend(self.set_focused(Some(item_id)));
                        effects.extend(self.toggle_checked(item_id));
                    }
                    return effects;
                }
                if let Some(item_id) = toggle_for(raw) {
                    if self.is_visible_enabled(item_id) {
                        effects.extend(self.set_focused(Some(item_id)));
                        effects.extend(self.toggle_expand(item_id));
                    }
                    return effects;
                }
                if !self.is_visible_enabled(raw) {
                    return effects;
                }
                effects.extend(self.set_focused(Some(raw)));
                effects.extend(self.selection.select(raw));
                if self.collection.has_children(raw) {
                    effects.extend(self.toggle_expand(raw));
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                match key {
                    Key::ArrowDown => {
                        let mut effects = self.typeahead.reset();
                        effects.extend(self.move_vertical(1));
                        effects
                    }
                    Key::ArrowUp => {
                        let mut effects = self.typeahead.reset();
                        effects.extend(self.move_vertical(-1));
                        effects
                    }
                    Key::Home => {
                        let mut effects = self.typeahead.reset();
                        let first = self.enabled_visible_ids().first().copied();
                        effects.extend(self.set_focused(first));
                        effects
                    }
                    Key::End => {
                        let mut effects = self.typeahead.reset();
                        let last = self.enabled_visible_ids().last().copied();
                        effects.extend(self.set_focused(last));
                        effects
                    }
                    Key::ArrowRight => {
                        let mut effects = self.typeahead.reset();
                        let Some(cur) = self.focused else {
                            effects.extend(self.move_vertical(1));
                            return effects;
                        };
                        if self.collection.has_children(cur) {
                            if !self.collection.is_expanded(cur) {
                                effects.extend(self.expand(cur));
                            } else if let Some(child) = self.collection.first_enabled_child(cur) {
                                effects.extend(self.set_focused(Some(child)));
                            }
                        }
                        effects
                    }
                    Key::ArrowLeft => {
                        let mut effects = self.typeahead.reset();
                        let Some(cur) = self.focused else {
                            return effects;
                        };
                        if self.collection.is_expanded(cur)
                            && self.collection.find(cur).is_some_and(|n| !n.disabled)
                        {
                            effects.extend(self.collapse(cur));
                            return effects;
                        }
                        let mut ancestor = self.collection.parent_of(cur);
                        let max_steps = self.collection.nodes().len();
                        let mut steps = 0;
                        while let Some(pid) = ancestor {
                            steps += 1;
                            if steps > max_steps {
                                break;
                            }
                            let Some(parent) = self.collection.find(pid) else {
                                break;
                            };
                            if !parent.disabled {
                                effects.extend(self.set_focused(Some(pid)));
                                break;
                            }
                            ancestor = parent.parent;
                        }
                        effects
                    }
                    Key::Space if !repeat => {
                        let mut effects = self.typeahead.reset();
                        let Some(cur) = self.focused else {
                            return effects;
                        };
                        if !self.is_visible_enabled(cur) {
                            return effects;
                        }
                        if self.checkable {
                            effects.extend(self.toggle_checked(cur));
                        } else {
                            effects.extend(self.selection.select(cur));
                        }
                        effects
                    }
                    Key::Enter if !repeat => {
                        let mut effects = self.typeahead.reset();
                        let Some(cur) = self.focused else {
                            return effects;
                        };
                        if !self.is_visible_enabled(cur) {
                            return effects;
                        }
                        effects.extend(self.selection.select(cur));
                        effects.push(Effect::Activated(cur));
                        effects
                    }
                    Key::Character(text) if text == "*" => {
                        if *repeat {
                            return Vec::new();
                        }
                        let mut effects = self.typeahead.reset();
                        if let Some(cur) = self.focused {
                            effects.extend(self.expand_all_siblings(cur));
                        }
                        effects
                    }
                    Key::Character(text) if !repeat => {
                        let items: Vec<TypeaheadItem> = self
                            .collection
                            .visible_rows()
                            .into_iter()
                            .map(|r| TypeaheadItem {
                                id: r.id,
                                label: r.label,
                                disabled: r.disabled,
                            })
                            .collect();
                        let result = self.typeahead.handle_char(text, now, &items, self.focused);
                        let mut effects = result.effects;
                        if let Some(matched) = result.matched {
                            effects.extend(self.set_focused(Some(matched)));
                        }
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if !self.is_visible_enabled(*target) {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => {
                        let mut effects = self.typeahead.reset();
                        effects.extend(self.set_focused(Some(*target)));
                        effects
                    }
                    SemanticAction::Click => {
                        let mut effects = self.typeahead.reset();
                        effects.extend(self.set_focused(Some(*target)));
                        effects.extend(self.selection.select(*target));
                        if self.collection.has_children(*target) {
                            effects.extend(self.toggle_expand(*target));
                        }
                        effects.push(Effect::Activated(*target));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::TimerFired(id) => self.typeahead.handle_timer(*id),
            InputEvent::WindowFocused(false) => self.typeahead.reset(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;
    use uicraft_behaviors::{
        Modifiers, Point, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    fn rich_tree(checkable: bool) -> Tree {
        Tree::new(
            vec![
                TreeNodeData {
                    id: NodeId(1),
                    label: "crates".into(),
                    parent: None,
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(2),
                    label: "uicraft-behaviors".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(3),
                    label: "tree.rs".into(),
                    parent: Some(NodeId(2)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(4),
                    label: "uicraft-primitives".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(5),
                    label: "data_grid.rs".into(),
                    parent: Some(NodeId(4)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(6),
                    label: "examples".into(),
                    parent: None,
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(7),
                    label: "studio.rs".into(),
                    parent: Some(NodeId(6)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(8),
                    label: "Cargo.lock (locked)".into(),
                    parent: None,
                    disabled: true,
                },
            ],
            [NodeId(1)],
            checkable,
            TimerId(1),
        )
    }

    fn key(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn tree_navigates_expand_collapse_parent_child_and_checks() {
        let mut tree = Tree::new(
            vec![
                TreeNodeData {
                    id: NodeId(1),
                    label: "crates".into(),
                    parent: None,
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(2),
                    label: "uicraft-behaviors".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(3),
                    label: "uicraft-primitives".into(),
                    parent: Some(NodeId(1)),
                    disabled: false,
                },
            ],
            [],
            true,
            TimerId(1),
        );

        let press = |t: &mut Tree, key: Key| {
            t.handle_event(
                &InputEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                Timestamp(10),
            );
        };

        // ArrowDown -> focus 'crates' (NodeId 1).
        press(&mut tree, Key::ArrowDown);
        assert_eq!(tree.focused(), Some(NodeId(1)));
        assert!(!tree.is_expanded(NodeId(1)));

        // ArrowRight lần 1 -> mở 'crates'.
        press(&mut tree, Key::ArrowRight);
        assert!(tree.is_expanded(NodeId(1)));
        assert_eq!(tree.focused(), Some(NodeId(1)));

        // ArrowRight lần 2 -> đi vào con đầu 'uicraft-behaviors' (NodeId 2).
        press(&mut tree, Key::ArrowRight);
        assert_eq!(tree.focused(), Some(NodeId(2)));

        // Space -> check 'uicraft-behaviors' -> 'crates' thành Indeterminate!
        press(&mut tree, Key::Space);
        assert_eq!(tree.checked_state(NodeId(2)), CheckedState::Checked);
        assert_eq!(tree.checked_state(NodeId(1)), CheckedState::Indeterminate);

        // ArrowLeft từ nút lá -> quay lên cha 'crates' (NodeId 1).
        press(&mut tree, Key::ArrowLeft);
        assert_eq!(tree.focused(), Some(NodeId(1)));

        // ArrowLeft từ nhánh đang mở -> thu gọn 'crates'.
        press(&mut tree, Key::ArrowLeft);
        assert!(!tree.is_expanded(NodeId(1)));
    }

    #[test]
    fn asterisk_expands_all_closed_enabled_siblings_without_moving_focus_or_typeahead() {
        let mut tree = rich_tree(true);
        tree.sync_focus(Some(NodeId(2)));
        // Focus on nested child NodeId(2) ('uicraft-behaviors'): its sibling branch is NodeId(4) ('uicraft-primitives').
        // Shift+* expands both without moving focus and without putting '*' into typeahead.
        let eff = tree.handle_event(
            &key(
                Key::Character("*".into()),
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ),
            Timestamp(10),
        );
        assert_eq!(tree.focused(), Some(NodeId(2)));
        assert_eq!(tree.typeahead_query(), "");
        assert!(tree.is_expanded(NodeId(2)));
        assert!(tree.is_expanded(NodeId(4)));
        assert!(!tree.is_expanded(NodeId(6)));
        assert!(eff.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));
        assert!(eff.contains(&Effect::OpenChanged {
            target: NodeId(4),
            open: true
        }));
        assert!(!eff.iter().any(|e| matches!(e, Effect::SetFocus(_))));
    }

    #[test]
    fn sibling_position_and_semantics_emit_apg_attributes_and_pass_audit() {
        for checkable in [false, true] {
            let mut tree = rich_tree(checkable);
            assert!(tree.is_checkable() == checkable);
            assert_eq!(tree.sibling_position(NodeId(1)), Some((1, 3)));
            assert_eq!(tree.sibling_position(NodeId(6)), Some((2, 3)));
            assert_eq!(tree.sibling_position(NodeId(8)), Some((3, 3)));
            assert_eq!(tree.sibling_position(NodeId(2)), Some((1, 2)));
            assert_eq!(tree.sibling_position(NodeId(4)), Some((2, 2)));
            assert_eq!(tree.sibling_position(NodeId(999)), None);

            if checkable {
                tree.toggle_checked(NodeId(3));
            }
            tree.select(NodeId(2));

            let tree_id = NodeId(100);
            let mut sem = SemanticsTree::new(NodeId(0));
            sem.push(SemanticsNode::new(NodeId(0), Role::Window, "Root").with_children([tree_id]));
            let nodes = tree.semantics_nodes(
                tree_id,
                "Workspace",
                |id| Cow::Owned(tree.collection().find(id).unwrap().label.clone()),
                |_| Rect::default(),
            );
            for node in nodes {
                sem.push(node);
            }
            sem.focused = tree.focus_stop();
            assert!(audit_semantics_tree(&sem).is_empty());

            let root_tree = sem.find(tree_id).unwrap();
            assert_eq!(root_tree.role, Role::Tree);
            assert_eq!(
                root_tree.children,
                vec![NodeId(1), NodeId(2), NodeId(4), NodeId(6), NodeId(8)]
            );

            // Branches have expanded = Some(...); leaves have expanded = None!
            let crates = sem.find(NodeId(1)).unwrap();
            assert_eq!(crates.level, Some(1));
            assert_eq!(crates.pos_in_set, Some(1));
            assert_eq!(crates.set_size, Some(3));
            assert_eq!(crates.expanded, Some(true));
            assert_eq!(
                crates.checked,
                checkable.then_some(CheckedState::Indeterminate)
            );

            let behaviors = sem.find(NodeId(2)).unwrap();
            assert_eq!(behaviors.level, Some(2));
            assert_eq!(behaviors.pos_in_set, Some(1));
            assert_eq!(behaviors.set_size, Some(2));
            assert_eq!(behaviors.expanded, Some(false));
            assert_eq!(behaviors.selected, Some(true));

            let locked = sem.find(NodeId(8)).unwrap();
            assert!(locked.disabled);
            assert_eq!(locked.level, Some(1));
            assert_eq!(locked.pos_in_set, Some(3));
            assert_eq!(locked.set_size, Some(3));
            assert_eq!(locked.expanded, None);
            assert_eq!(locked.checked, checkable.then_some(CheckedState::Unchecked));
        }
    }

    #[test]
    fn modifier_guards_disabled_parent_skipping_and_window_blur_typeahead_reset() {
        let mut tree = Tree::new(
            vec![
                TreeNodeData {
                    id: NodeId(1),
                    label: "Root".into(),
                    parent: None,
                    disabled: false,
                },
                TreeNodeData {
                    id: NodeId(2),
                    label: "Locked Group".into(),
                    parent: Some(NodeId(1)),
                    disabled: true,
                },
                TreeNodeData {
                    id: NodeId(3),
                    label: "Child Leaf".into(),
                    parent: Some(NodeId(2)),
                    disabled: false,
                },
            ],
            [NodeId(1), NodeId(2)],
            false,
            TimerId(7),
        );

        tree.sync_focus(Some(NodeId(3)));
        for mods in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            assert!(
                tree.handle_event(&key(Key::ArrowLeft, mods), Timestamp(10))
                    .is_empty()
            );
            assert!(
                tree.handle_event(&key(Key::Space, mods), Timestamp(10))
                    .is_empty()
            );
            assert!(
                tree.handle_event(&key(Key::Enter, mods), Timestamp(10))
                    .is_empty()
            );
            assert!(
                tree.handle_event(&key(Key::Character("*".into()), mods), Timestamp(10))
                    .is_empty()
            );
            assert!(
                tree.handle_event(&key(Key::Character("r".into()), mods), Timestamp(10))
                    .is_empty()
            );
        }
        assert_eq!(tree.focused(), Some(NodeId(3)));

        // ArrowLeft from Child Leaf skips disabled parent NodeId(2) and focuses enabled NodeId(1).
        tree.handle_event(&key(Key::ArrowLeft, Modifiers::default()), Timestamp(20));
        assert_eq!(tree.focused(), Some(NodeId(1)));

        // Typeahead with Shift (uppercase) works; WindowFocused(false) & ArrowLeft/Right reset query.
        tree.handle_event(
            &key(
                Key::Character("C".into()),
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ),
            Timestamp(30),
        );
        assert_eq!(tree.focused(), Some(NodeId(3)));
        assert_eq!(tree.typeahead_query(), "c");
        let blur_eff = tree.handle_event(&InputEvent::WindowFocused(false), Timestamp(40));
        assert!(blur_eff.contains(&Effect::CancelTimer(TimerId(7))));
        assert_eq!(tree.typeahead_query(), "");

        tree.handle_event(
            &key(Key::Character("r".into()), Modifiers::default()),
            Timestamp(50),
        );
        assert_eq!(tree.typeahead_query(), "r");
        tree.handle_event(&key(Key::ArrowRight, Modifiers::default()), Timestamp(60));
        assert_eq!(tree.typeahead_query(), "");
    }

    #[test]
    fn semantic_actions_focus_stop_and_handle_event_with_parts() {
        let mut tree = rich_tree(true);
        // Initially nothing focused/selected -> focus_stop falls back to first enabled visible row.
        assert_eq!(tree.focus_stop(), Some(NodeId(1)));

        // Selecting a collapsed child does not expose a hidden focus_stop; falls back to visible row.
        tree.select(NodeId(3));
        assert_eq!(tree.focus_stop(), Some(NodeId(1)));

        // Selecting visible enabled row NodeId(4) makes it focus_stop when unfocused.
        tree.select(NodeId(4));
        assert_eq!(tree.focus_stop(), Some(NodeId(4)));

        // Disabled or hidden nodes cannot receive focus via SemanticAction.
        assert!(
            tree.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(8),
                    action: SemanticAction::Focus,
                },
                Timestamp(10),
            )
            .is_empty()
        );
        assert!(
            tree.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(3),
                    action: SemanticAction::Click,
                },
                Timestamp(10),
            )
            .is_empty()
        );

        // SemanticAction::Focus focuses enabled visible item; Click selects, toggles branch & activates.
        let focus_eff = tree.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Focus,
            },
            Timestamp(20),
        );
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(2))));
        assert_eq!(tree.focused(), Some(NodeId(2)));

        let click_eff = tree.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Click,
            },
            Timestamp(30),
        );
        assert!(tree.is_selected(NodeId(2)));
        assert!(tree.is_expanded(NodeId(2)));
        assert!(click_eff.contains(&Effect::Activated(NodeId(2))));

        // handle_event_with_parts: checkbox click toggles checked without toggling expand!
        let cb_id = |id: NodeId| NodeId(id.0 + 1000);
        let toggle_id = |id: NodeId| NodeId(id.0 + 2000);
        let cb_from = |target: NodeId| {
            target
                .0
                .checked_sub(1000)
                .filter(|&v| v > 0 && v < 100)
                .map(NodeId)
        };
        let toggle_from = |target: NodeId| {
            target
                .0
                .checked_sub(2000)
                .filter(|&v| v > 0 && v < 100)
                .map(NodeId)
        };

        let cb_eff = tree.handle_event_with_parts(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(cb_id(NodeId(3))),
            },
            Timestamp(40),
            cb_from,
            toggle_from,
        );
        assert_eq!(tree.focused(), Some(NodeId(3)));
        assert_eq!(tree.checked_state(NodeId(3)), CheckedState::Checked);
        assert_eq!(tree.checked_state(NodeId(2)), CheckedState::Checked);
        assert!(cb_eff.contains(&Effect::CheckedChanged {
            target: NodeId(3),
            state: CheckedState::Checked
        }));

        // Clicking checkbox on expanded branch NodeId(2) unchecks it WITHOUT collapsing it!
        tree.handle_event_with_parts(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(cb_id(NodeId(2))),
            },
            Timestamp(50),
            cb_from,
            toggle_from,
        );
        assert!(tree.is_expanded(NodeId(2)));
        assert_eq!(tree.checked_state(NodeId(3)), CheckedState::Unchecked);

        // Clicking chevron toggle target toggles expand WITHOUT changing selection!
        tree.handle_event_with_parts(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(toggle_id(NodeId(2))),
            },
            Timestamp(60),
            cb_from,
            toggle_from,
        );
        assert!(!tree.is_expanded(NodeId(2)));
        assert_eq!(tree.focused(), Some(NodeId(2)));
        assert_eq!(tree.selected_id(), Some(NodeId(2)));

        // Non-checkable tree treats toggle_checked & Space as selection only.
        let mut plain = rich_tree(false);
        assert!(plain.toggle_checked(NodeId(1)).is_empty());
        plain.sync_focus(Some(NodeId(6)));
        plain.handle_event(&key(Key::Space, Modifiers::default()), Timestamp(70));
        assert_eq!(plain.selected_id(), Some(NodeId(6)));
        plain.handle_event(&key(Key::Enter, Modifiers::default()), Timestamp(80));
        assert_eq!(plain.selected_id(), Some(NodeId(6)));
    }
}
