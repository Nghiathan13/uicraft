//! Primitives `SortableList` & `KanbanBoard`:
//! Bọc trực tiếp 2 hành vi kéo-thả cực mạnh của `uicraft-behaviors` ([`ReorderBehavior`] & [`CrossContainerDnd`])
//! thành component headless hoàn chỉnh kèm **100% Auto-Semantics**!
//! - `SortableList`: sắp xếp lại 1 danh sách bằng Chuột (`CapturePointer`) & Bàn phím (`Space` → `↑/↓` → `Enter`/`Esc`).
//! - `KanbanBoard`: kéo-thả thẻ xuyên nhiều cột (`Todo → Doing → Done`) bằng Chuột & Bàn phím, tự bỏ qua cột bị `disabled`.
//!
//! Spec: dnd-kit / Atlassian Pragmatic Drag and Drop (`SortableList` & `KanbanBoard`)

use std::borrow::Cow;

use uicraft_behaviors::{
    ContainerDescriptor, ContainerId, CrossContainerDnd, CrossDropOutcome, DropTarget, Effect,
    InputEvent, Key, NodeId, Point, PointerButton, Rect, ReorderBehavior, Role, SemanticAction,
    SemanticsNode, apply_cross_container_transfer, apply_same_container_move,
};

// ============================================================================
// 1. SortableList (Single-Container Reorder)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortableItem {
    pub id: NodeId,
    pub label: String,
}

impl SortableItem {
    pub fn new(id: NodeId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SortableList {
    list_id: NodeId,
    items: Vec<SortableItem>,
    reorder: ReorderBehavior,
    focused: Option<NodeId>,
}

impl SortableList {
    pub fn new(list_id: NodeId, items: Vec<SortableItem>) -> Self {
        let order = items.iter().map(|i| i.id).collect();
        let focused = items.first().map(|i| i.id);
        Self {
            list_id,
            items,
            reorder: ReorderBehavior::new(order),
            focused,
        }
    }

    pub fn items(&self) -> Vec<&SortableItem> {
        self.reorder
            .order()
            .iter()
            .filter_map(|id| self.items.iter().find(|it| it.id == *id))
            .collect()
    }

    pub fn order(&self) -> &[NodeId] {
        self.reorder.order()
    }

    pub fn is_reordering(&self) -> bool {
        self.reorder.is_reordering()
    }

    pub fn active_item(&self) -> Option<NodeId> {
        self.reorder.active_item()
    }

    pub const fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        self.focused = id;
        match id {
            Some(nid) => vec![Effect::SetFocus(nid), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        hovered_index: Option<usize>,
    ) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if let Some(tid) = *target
                    && self.reorder.order().contains(&tid)
                {
                    self.focused = Some(tid);
                    let mut eff = vec![Effect::SetFocus(tid)];
                    eff.extend(self.reorder.start_pointer(tid));
                    return eff;
                }
                Vec::new()
            }
            InputEvent::PointerMoved { .. } if self.reorder.is_reordering() => {
                if let Some(idx) = hovered_index {
                    self.reorder.move_to_index(idx)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, .. }
                if *button == PointerButton::Primary && self.reorder.is_reordering() =>
            {
                self.reorder.commit()
            }
            InputEvent::KeyDown { key, .. } => {
                if self.reorder.is_reordering() {
                    return self.reorder.handle_key_down(key);
                }
                let ord = self.reorder.order();
                let cur_idx = self
                    .focused
                    .and_then(|f| ord.iter().position(|&id| id == f));
                match key {
                    Key::Space => {
                        if let Some(f) = self.focused {
                            self.reorder.start_keyboard(f)
                        } else {
                            Vec::new()
                        }
                    }
                    Key::ArrowDown => {
                        if let Some(i) = cur_idx
                            && i + 1 < ord.len()
                        {
                            self.set_focused(Some(ord[i + 1]))
                        } else {
                            Vec::new()
                        }
                    }
                    Key::ArrowUp => {
                        if let Some(i) = cur_idx
                            && i > 0
                        {
                            self.set_focused(Some(ord[i - 1]))
                        } else {
                            Vec::new()
                        }
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Focus if self.reorder.order().contains(target) => {
                    self.set_focused(Some(*target))
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Listbox` + các `Role::ListboxOption` theo đúng thứ tự hiện tại).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        list_bounds: Rect,
        item_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let ordered = self.items();
        let child_ids: Vec<NodeId> = ordered.iter().map(|it| it.id).collect();
        let mut nodes = Vec::with_capacity(ordered.len() + 1);
        nodes.push(
            SemanticsNode::new(self.list_id, Role::Listbox, label)
                .with_bounds(list_bounds)
                .with_children(child_ids),
        );
        for (i, it) in ordered.iter().enumerate() {
            let b = item_bounds.get(i).copied().unwrap_or(list_bounds);
            nodes.push(
                SemanticsNode::new(it.id, Role::ListboxOption, it.label.clone())
                    .with_bounds(b)
                    .with_selected(self.active_item() == Some(it.id)),
            );
        }
        nodes
    }
}

// ============================================================================
// 2. KanbanBoard (Multi-Container Cross-DnD)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanbanCard {
    pub id: NodeId,
    pub title: String,
}

impl KanbanCard {
    pub fn new(id: NodeId, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KanbanColumn {
    pub container_id: ContainerId,
    pub node_id: NodeId,
    pub title: String,
    pub disabled: bool,
    pub cards: Vec<KanbanCard>,
}

impl KanbanColumn {
    pub fn new(
        container_id: ContainerId,
        node_id: NodeId,
        title: impl Into<String>,
        cards: Vec<KanbanCard>,
    ) -> Self {
        Self {
            container_id,
            node_id,
            title: title.into(),
            disabled: false,
            cards,
        }
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Debug, Clone)]
pub struct KanbanBoard {
    board_id: NodeId,
    columns: Vec<KanbanColumn>,
    dnd: CrossContainerDnd,
    focused_card: Option<NodeId>,
}

impl KanbanBoard {
    pub fn new(board_id: NodeId, columns: Vec<KanbanColumn>) -> Self {
        let focused_card = columns
            .iter()
            .flat_map(|c| c.cards.iter())
            .next()
            .map(|c| c.id);
        Self {
            board_id,
            columns,
            dnd: CrossContainerDnd::new(),
            focused_card,
        }
    }

    pub fn columns(&self) -> &[KanbanColumn] {
        &self.columns
    }

    pub const fn dnd(&self) -> &CrossContainerDnd {
        &self.dnd
    }

    pub const fn is_dragging(&self) -> bool {
        self.dnd.is_dragging()
    }

    pub const fn focused_card(&self) -> Option<NodeId> {
        self.focused_card
    }

    pub fn set_focused_card(&mut self, card_id: Option<NodeId>) -> Vec<Effect> {
        self.focused_card = card_id;
        match card_id {
            Some(id) => vec![Effect::SetFocus(id), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    fn locate_card(&self, card_id: NodeId) -> Option<(ContainerId, usize)> {
        for col in &self.columns {
            if let Some(idx) = col.cards.iter().position(|c| c.id == card_id) {
                return Some((col.container_id, idx));
            }
        }
        None
    }

    fn descriptors(&self) -> Vec<ContainerDescriptor> {
        self.columns
            .iter()
            .map(|c| ContainerDescriptor {
                id: c.container_id,
                item_count: c.cards.len(),
                disabled: c.disabled,
            })
            .collect()
    }

    fn apply_outcome(&mut self, outcome: CrossDropOutcome) {
        let from_col = self
            .columns
            .iter()
            .position(|c| c.container_id == outcome.from_container);
        let to_col = self
            .columns
            .iter()
            .position(|c| c.container_id == outcome.to.container);
        let (Some(fc), Some(tc)) = (from_col, to_col) else {
            return;
        };
        if self.columns[tc].disabled {
            return;
        }
        if fc == tc {
            apply_same_container_move(
                &mut self.columns[fc].cards,
                outcome.from_index,
                outcome.to.position,
            );
        } else {
            let (left, right) = if fc < tc {
                let (a, b) = self.columns.split_at_mut(tc);
                (&mut a[fc].cards, &mut b[0].cards)
            } else {
                let (a, b) = self.columns.split_at_mut(fc);
                (&mut b[0].cards, &mut a[tc].cards)
            };
            let _ = apply_cross_container_transfer(
                left,
                right,
                outcome.from_index,
                outcome.to.position,
            );
        }
    }

    pub fn pointer_down(
        &mut self,
        button: PointerButton,
        card_id: NodeId,
        position: Point,
    ) -> Vec<Effect> {
        let Some((cid, idx)) = self.locate_card(card_id) else {
            return Vec::new();
        };
        self.focused_card = Some(card_id);
        let mut eff = vec![Effect::SetFocus(card_id)];
        eff.extend(self.dnd.pointer_down(button, card_id, cid, idx, position));
        eff
    }

    pub fn pointer_move(
        &mut self,
        position: Point,
        hovered_target: Option<DropTarget>,
    ) -> Vec<Effect> {
        self.dnd.pointer_move(position, hovered_target)
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        let (outcome, eff) = self.dnd.pointer_up(button);
        if let Some(out) = outcome {
            self.apply_outcome(out);
        }
        (outcome, eff)
    }

    pub fn handle_key_down(&mut self, key: &Key) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        let focused = self
            .focused_card
            .and_then(|id| self.locate_card(id).map(|(c, idx)| (id, c, idx)));
        let descs = self.descriptors();
        let (outcome, eff) = self.dnd.handle_key_down(key, focused, &descs);
        if let Some(out) = outcome {
            self.apply_outcome(out);
        }
        (outcome, eff)
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: `Role::Group` (Board) -> `Role::Region` (Columns) -> `Role::Button` (Cards).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        board_bounds: Rect,
        column_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let col_ids: Vec<NodeId> = self.columns.iter().map(|c| c.node_id).collect();
        let total_cards: usize = self.columns.iter().map(|c| c.cards.len()).sum();
        let mut nodes = Vec::with_capacity(1 + self.columns.len() + total_cards);

        nodes.push(
            SemanticsNode::new(self.board_id, Role::Group, label)
                .with_bounds(board_bounds)
                .with_children(col_ids),
        );
        for (ci, col) in self.columns.iter().enumerate() {
            let cb = column_bounds.get(ci).copied().unwrap_or(board_bounds);
            let card_ids: Vec<NodeId> = col.cards.iter().map(|card| card.id).collect();
            nodes.push(
                SemanticsNode::new(col.node_id, Role::Region, col.title.clone())
                    .with_bounds(cb)
                    .with_disabled(col.disabled)
                    .with_children(card_ids),
            );
            for card in &col.cards {
                let dragging = self.dnd.active().is_some_and(|a| a.item == card.id);
                nodes.push(
                    SemanticsNode::new(card.id, Role::Button, card.title.clone())
                        .with_bounds(cb)
                        .with_disabled(col.disabled)
                        .with_selected(dragging),
                );
            }
        }
        nodes
    }
}
