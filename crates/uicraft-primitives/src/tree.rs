//! Primitive `Tree`: Ghép `TreeCollection` + `TreeChecked` + `SelectionModel` + `Typeahead`.
//! Chuẩn điều hướng WAI-ARIA APG TreeView:
//! - `↑` / `↓` / `Home` / `End`: di chuyển qua các hàng đang hiển thị (`visible_rows`).
//! - `→`: nếu nhánh đang đóng -> mở nhánh; nếu đang mở -> nhảy xuống con đầu tiên.
//! - `←`: nếu nhánh đang mở -> đóng nhánh; ngược lại -> nhảy lên node cha.
//! - `Space`: đảo trạng thái checkbox 3 nấc (`TreeChecked`) nếu bật checkable, ngược lại chọn mục.
//! - Gõ chữ: chạy `Typeahead` trên các hàng đang hiển thị.
//!
//! Spec: W3C WAI-ARIA APG Tree View Pattern

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, Key, NodeId, PointerButton, SelectionMode, SelectionModel,
    TimerId, Timestamp, TreeChecked, TreeCollection, TreeNodeData, Typeahead, TypeaheadItem,
    VisibleTreeRow,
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

    pub fn visible_rows(&self) -> Vec<VisibleTreeRow> {
        self.collection.visible_rows()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focused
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
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let mut effects = self.typeahead.reset();
                let Some(id) = *target else {
                    effects.extend(self.set_focused(None));
                    return effects;
                };
                if self.collection.find(id).is_none_or(|n| n.disabled) {
                    return effects;
                }
                effects.extend(self.set_focused(Some(id)));
                effects.extend(self.selection.select(id));
                if self.collection.has_children(id) {
                    effects.extend(self.collection.toggle_expand(id));
                }
                effects
            }
            InputEvent::KeyDown { key, repeat, .. } => match key {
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
                    let Some(cur) = self.focused else {
                        return self.move_vertical(1);
                    };
                    if self.collection.has_children(cur) {
                        if !self.collection.is_expanded(cur) {
                            self.collection.expand(cur)
                        } else if let Some(child) = self.collection.first_enabled_child(cur) {
                            self.set_focused(Some(child))
                        } else {
                            Vec::new()
                        }
                    } else {
                        Vec::new()
                    }
                }
                Key::ArrowLeft => {
                    let Some(cur) = self.focused else {
                        return Vec::new();
                    };
                    if self.collection.is_expanded(cur) {
                        self.collection.collapse(cur)
                    } else if let Some(parent) = self.collection.parent_of(cur) {
                        self.set_focused(Some(parent))
                    } else {
                        Vec::new()
                    }
                }
                Key::Space if !repeat => {
                    let Some(cur) = self.focused else {
                        return Vec::new();
                    };
                    if self.checkable {
                        self.checked.toggle(&self.collection, cur)
                    } else {
                        self.selection.select(cur)
                    }
                }
                Key::Enter if !repeat => {
                    let Some(cur) = self.focused else {
                        return Vec::new();
                    };
                    let mut effects = self.selection.select(cur);
                    effects.push(Effect::Activated(cur));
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
            },
            InputEvent::TimerFired(id) => self.typeahead.handle_timer(*id),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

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
}
