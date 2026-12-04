//! Single-choice segments with WAI-ARIA radio semantics and shared radio interaction.
//!
//! Spec: W3C WAI-ARIA APG Radio Group Pattern (Segmented Control)

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, Rect, Role,
    SemanticsNode,
};

use crate::RadioGroup;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentItem {
    pub id: NodeId,
    pub value: String,
    pub label: String,
    pub disabled: bool,
}

impl SegmentItem {
    pub fn new(id: NodeId, value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id,
            value: value.into(),
            label: label.into(),
            disabled: false,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub struct SegmentedControl {
    group_id: NodeId,
    items: Vec<SegmentItem>,
    radio: RadioGroup,
}

impl SegmentedControl {
    pub fn new(
        group_id: NodeId,
        items: impl IntoIterator<Item = SegmentItem>,
        initial_selected: Option<NodeId>,
    ) -> Self {
        Self::with_orientation(group_id, Orientation::Horizontal, items, initial_selected)
    }

    pub fn with_orientation(
        group_id: NodeId,
        orientation: Orientation,
        items: impl IntoIterator<Item = SegmentItem>,
        initial_selected: Option<NodeId>,
    ) -> Self {
        let items: Vec<SegmentItem> = items.into_iter().collect();
        let focus_items = items
            .iter()
            .map(|it| {
                if it.disabled {
                    FocusItem::disabled(it.id)
                } else {
                    FocusItem::enabled(it.id)
                }
            })
            .collect();
        Self {
            group_id,
            items,
            radio: RadioGroup::new(focus_items, orientation, initial_selected),
        }
    }

    pub fn group_id(&self) -> NodeId {
        self.group_id
    }

    pub fn items(&self) -> &[SegmentItem] {
        &self.items
    }

    pub fn selected_id(&self) -> Option<NodeId> {
        self.radio.selected()
    }

    pub fn selected_value(&self) -> Option<&str> {
        let id = self.selected_id()?;
        self.items
            .iter()
            .find(|it| it.id == id)
            .map(|it| it.value.as_str())
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.radio.is_selected(id)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.radio.focused()
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.radio.contains(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.radio.is_pressed(id)
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        self.radio.set_focused(target)
    }

    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.contains(id) || self.radio.is_disabled(id) {
            return Vec::new();
        }
        let mut effects = self.radio.set_focused(Some(id));
        effects.extend(self.radio.select(id));
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if let InputEvent::KeyDown {
            key,
            modifiers,
            repeat,
        } = event
            && let Some(focused) = self.focused()
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.meta
        {
            // Keep the established shortcuts in addition to the radio group keys.
            let target = match key {
                Key::Home => self
                    .items
                    .iter()
                    .find(|item| !item.disabled)
                    .map(|item| item.id),
                Key::End => self
                    .items
                    .iter()
                    .rfind(|item| !item.disabled)
                    .map(|item| item.id),
                Key::Enter if !repeat => Some(focused),
                _ => None,
            };
            if let Some(target) = target {
                return self.select(target);
            }
        }
        self.radio.handle_event(event)
    }

    pub fn group_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.group_id, Role::RadioGroup, label)
            .with_bounds(bounds)
            .with_orientation(self.radio.orientation())
            .with_children(self.items.iter().map(|item| item.id))
    }

    pub fn item_semantics(&self, item: &SegmentItem, bounds: Rect) -> SemanticsNode {
        let index = self.items.iter().position(|entry| entry.id == item.id);
        self.item_semantics_at(item, bounds, index)
    }

    fn item_semantics_at(
        &self,
        item: &SegmentItem,
        bounds: Rect,
        index: Option<usize>,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(item.id, Role::Radio, item.label.clone())
            .with_bounds(bounds)
            .with_disabled(item.disabled)
            .with_checked(if self.is_selected(item.id) {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            });
        if let Some(index) = index {
            node = node
                .with_pos_in_set(index + 1)
                .with_set_size(self.items.len());
        }
        node
    }

    pub fn semantics_nodes(
        &self,
        group_label: impl Into<Cow<'static, str>>,
        group_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut out = Vec::with_capacity(self.items.len() + 1);
        out.push(self.group_semantics(group_label, group_bounds));
        for (idx, item) in self.items.iter().enumerate() {
            out.push(self.item_semantics_at(item, item_bounds(item.id), Some(idx)));
        }
        out
    }
}
