//! Primitive `SegmentedControl` (bộ chọn phân đoạn đơn — chuẩn Vercel / macOS / UI SDK):
//! - Ghép `RovingFocus` + `SelectionModel::Single`, điều hướng bàn phím `Left`/`Right`/`Home`/`End`
//!   hoặc click chuột.
//! - Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::RadioGroup` + `Role::Radio` kèm `checked`,
//!   `pos_in_set`, `set_size` — 0 vi phạm `audit_semantics_tree()`).
//!
//! Spec: Apple macOS HIG + Vercel UI SDK `SegmentedControl` + WAI-ARIA APG Radio Group

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, Rect,
    Role, RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction,
    SemanticsNode,
};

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
    orientation: Orientation,
    items: Vec<SegmentItem>,
    roving: RovingFocus,
    selection: SelectionModel,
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
        let focus_items: Vec<FocusItem> = items
            .iter()
            .map(|it| {
                if it.disabled {
                    FocusItem::disabled(it.id)
                } else {
                    FocusItem::enabled(it.id)
                }
            })
            .collect();
        let mut roving = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation,
                loop_navigation: true,
            },
        );
        let mut selection = SelectionModel::new(SelectionMode::Single, false);

        let default_id = initial_selected
            .filter(|id| items.iter().any(|it| it.id == *id && !it.disabled))
            .or_else(|| items.iter().find(|it| !it.disabled).map(|it| it.id));

        if let Some(id) = default_id {
            let _ = roving.set_focused(Some(id));
            let _ = selection.select(id);
        }

        Self {
            group_id,
            orientation,
            items,
            roving,
            selection,
        }
    }

    pub fn group_id(&self) -> NodeId {
        self.group_id
    }

    pub fn items(&self) -> &[SegmentItem] {
        &self.items
    }

    pub fn selected_id(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn selected_value(&self) -> Option<&str> {
        let id = self.selected_id()?;
        self.items
            .iter()
            .find(|it| it.id == id)
            .map(|it| it.value.as_str())
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.roving.focused()
    }

    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        if self.items.iter().any(|it| it.id == id && it.disabled)
            || !self.items.iter().any(|it| it.id == id)
        {
            return Vec::new();
        }
        let mut eff = self.roving.set_focused(Some(id));
        eff.extend(self.selection.select(id));
        eff.push(Effect::RequestRedraw);
        eff
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(id),
                ..
            } if self.items.iter().any(|it| it.id == *id && !it.disabled) => self.select(*id),

            InputEvent::KeyDown { key, .. } => {
                if matches!(key, Key::Space | Key::Enter) {
                    if let Some(id) = self.roving.focused() {
                        return self.select(id);
                    }
                    return Vec::new();
                }
                let moved = self.roving.handle_key_down(key);
                if !moved.is_empty()
                    && let Some(focused) = self.roving.focused()
                {
                    let mut eff = moved;
                    eff.extend(self.selection.select(focused));
                    eff.push(Effect::RequestRedraw);
                    return eff;
                }
                moved
            }

            InputEvent::SemanticAction {
                target,
                action: SemanticAction::Click | SemanticAction::Focus,
            } if self.items.iter().any(|it| it.id == *target && !it.disabled) => {
                self.select(*target)
            }

            _ => Vec::new(),
        }
    }

    pub fn semantics_nodes(
        &self,
        group_label: impl Into<Cow<'static, str>>,
        group_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let total = self.items.len();
        let mut out = Vec::with_capacity(total + 1);
        out.push(
            SemanticsNode::new(self.group_id, Role::RadioGroup, group_label)
                .with_bounds(group_bounds)
                .with_orientation(self.orientation)
                .with_children(self.items.iter().map(|it| it.id)),
        );
        for (idx, item) in self.items.iter().enumerate() {
            let checked = if self.is_selected(item.id) {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            };
            out.push(
                SemanticsNode::new(item.id, Role::Radio, item.label.clone())
                    .with_bounds(item_bounds(item.id))
                    .with_checked(checked)
                    .with_disabled(item.disabled)
                    .with_pos_in_set(idx + 1)
                    .with_set_size(total),
            );
        }
        out
    }
}
