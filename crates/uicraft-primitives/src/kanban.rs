//! Primitives `SortableList` & `KanbanBoard`:
//! Bọc trực tiếp 2 hành vi kéo-thả cực mạnh của `uicraft-behaviors` ([`ReorderBehavior`] & [`CrossContainerDnd`])
//! thành component headless hoàn chỉnh kèm **100% Auto-Semantics**!
//! - `SortableList`: sắp xếp lại 1 danh sách bằng Chuột (`CapturePointer`) & Bàn phím (`Space` → `↑/↓` → `Enter`/`Esc`).
//! - `KanbanBoard`: kéo-thả thẻ xuyên nhiều cột (`Todo → Doing → Done`) bằng Chuột & Bàn phím, tự bỏ qua cột bị `disabled`.
//!
//! Spec: dnd-kit / Atlassian Pragmatic Drag and Drop (`SortableList` & `KanbanBoard`)

use std::borrow::Cow;

use uicraft_behaviors::{
    ContainerDescriptor, ContainerId, CrossContainerDnd, CrossDropOutcome, DropPosition,
    DropTarget, Effect, InputEvent, Key, NodeId, Point, PointerButton, PressBehavior, Rect,
    ReorderBehavior, Role, SemanticAction, SemanticsNode, apply_cross_container_transfer,
    apply_same_container_move,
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

#[derive(Debug, Clone, Copy)]
enum ReorderNotice {
    Moved(NodeId),
    Canceled,
}

#[derive(Debug, Clone)]
pub struct SortableList {
    list_id: NodeId,
    items: Vec<SortableItem>,
    reorder: ReorderBehavior,
    selected: Option<NodeId>,
    focused: Option<NodeId>,
    pending_pointer: Option<(NodeId, Point)>,
    move_buttons: Option<[NodeId; 2]>,
    move_press: PressBehavior,
    notice: Option<ReorderNotice>,
}

impl SortableList {
    pub fn new(list_id: NodeId, items: Vec<SortableItem>) -> Self {
        let order = items.iter().map(|item| item.id).collect();
        let first = items.first().map(|item| item.id);
        Self {
            list_id,
            items,
            reorder: ReorderBehavior::new(order),
            selected: first,
            focused: first,
            pending_pointer: None,
            move_buttons: None,
            move_press: PressBehavior::new(),
            notice: None,
        }
    }

    pub const fn with_move_buttons(mut self, up: NodeId, down: NodeId) -> Self {
        self.move_buttons = Some([up, down]);
        self
    }

    pub const fn move_button_ids(&self) -> Option<[NodeId; 2]> {
        self.move_buttons
    }

    pub const fn id(&self) -> NodeId {
        self.list_id
    }

    pub fn items(&self) -> Vec<&SortableItem> {
        self.order()
            .iter()
            .filter_map(|&id| self.item(id))
            .collect()
    }

    fn item(&self, id: NodeId) -> Option<&SortableItem> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn order(&self) -> &[NodeId] {
        self.reorder.order()
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.order().contains(&id)
            || self
                .move_buttons
                .is_some_and(|buttons| buttons.contains(&id))
    }

    pub fn is_reordering(&self) -> bool {
        self.reorder.is_reordering()
    }

    pub fn is_pointer_reordering(&self) -> bool {
        self.reorder.is_pointer_reordering()
    }

    pub fn pointer_interaction_active(&self) -> bool {
        self.pending_pointer.is_some() || self.is_pointer_reordering()
    }

    pub fn active_item(&self) -> Option<NodeId> {
        self.reorder.active_item()
    }

    pub const fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    pub const fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn is_move_pressed(&self, id: NodeId) -> bool {
        self.move_press.is_pressed(id)
    }

    pub fn move_pressed(&self) -> Option<NodeId> {
        self.move_press.pressed()
    }

    fn index_of(&self, id: NodeId) -> Option<usize> {
        self.order().iter().position(|&item| item == id)
    }

    fn move_destination(&self, direction: isize) -> Option<(NodeId, usize)> {
        if self.is_reordering() {
            return None;
        }
        let item = self.selected?;
        let index = self.index_of(item)?.checked_add_signed(direction)?;
        (index < self.order().len()).then_some((item, index))
    }

    pub fn can_move_up(&self) -> bool {
        self.move_destination(-1).is_some()
    }

    pub fn can_move_down(&self) -> bool {
        self.move_destination(1).is_some()
    }

    fn move_direction(&self, id: NodeId) -> Option<isize> {
        let [up, down] = self.move_buttons?;
        if id == up {
            Some(-1)
        } else if id == down {
            Some(1)
        } else {
            None
        }
    }

    fn is_enabled_button(&self, id: NodeId) -> bool {
        self.move_direction(id)
            .is_some_and(|direction| self.move_destination(direction).is_some())
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> {
        let [up, down] = self.move_buttons.map_or([None; 2], |buttons| {
            buttons.map(|id| self.is_enabled_button(id).then_some(id))
        });
        [self.selected, up, down].into_iter().flatten()
    }

    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        let id = id.filter(|&id| self.order().contains(&id) || self.is_enabled_button(id));
        if self.focused == id {
            return if id.is_none() {
                self.cancel_reorder()
            } else {
                Vec::new()
            };
        }
        let mut effects = self.cancel_reorder();
        self.move_press.cancel_into(&mut effects);
        self.focused = id;
        if let Some(row) = id.filter(|id| self.order().contains(id))
            && self.selected != Some(row)
        {
            self.selected = Some(row);
            effects.push(Effect::SelectionChanged(vec![row]));
        }
        effects.push(id.map_or(Effect::ClearFocus, Effect::SetFocus));
        effects.push(Effect::RequestRedraw);
        effects
    }

    pub fn cancel_reorder(&mut self) -> Vec<Effect> {
        self.pending_pointer = None;
        if self.is_reordering() {
            self.notice = Some(ReorderNotice::Canceled);
        }
        self.reorder.cancel()
    }

    fn preview_move(&mut self, index: usize) -> Vec<Effect> {
        let mut effects = self.reorder.move_to_index(index);
        effects.retain(|effect| !matches!(effect, Effect::Reordered { .. }));
        effects
    }

    fn commit_reorder(&mut self) -> Vec<Effect> {
        let change = self
            .active_item()
            .and_then(|item| Some((item, self.reorder.original_index()?, self.index_of(item)?)));
        let mut effects = self.reorder.commit();
        if let Some((item, from, to)) = change
            && from != to
        {
            self.notice = Some(ReorderNotice::Moved(item));
            effects.push(Effect::Reordered { item, from, to });
        }
        effects
    }

    fn move_by_button(&mut self, button: NodeId, effects: &mut Vec<Effect>) {
        if let Some((item, to)) = self
            .move_direction(button)
            .and_then(|direction| self.move_destination(direction))
        {
            self.pending_pointer = None;
            effects.extend(self.reorder.move_item_to(item, to));
            self.notice = Some(ReorderNotice::Moved(item));
            if self
                .focused
                .is_some_and(|id| self.move_direction(id).is_some() && !self.is_enabled_button(id))
            {
                effects.extend(self.set_focused(Some(item)));
            }
        }
    }

    fn activate_button_press(&mut self, mut effects: Vec<Effect>) -> Vec<Effect> {
        if let Some(button) = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        }) {
            self.move_by_button(button, &mut effects);
        }
        effects
    }

    fn keyboard_step(&mut self, key: &Key, repeat: bool) -> Vec<Effect> {
        let Some(item) = self.focused else {
            return Vec::new();
        };
        if self.is_enabled_button(item) {
            return self.move_press.key_down(key, repeat, Some(item));
        }
        let Some(index) = self.index_of(item) else {
            return Vec::new();
        };
        if self.is_reordering() {
            if self.is_pointer_reordering() {
                return Vec::new();
            }
            match key {
                Key::ArrowUp | Key::ArrowLeft => self.preview_move(index.saturating_sub(1)),
                Key::ArrowDown | Key::ArrowRight => self.preview_move(index + 1),
                Key::Home => self.preview_move(0),
                Key::End => self.preview_move(self.order().len() - 1),
                Key::Space | Key::Enter if !repeat => self.commit_reorder(),
                _ => Vec::new(),
            }
        } else {
            let destination = match key {
                Key::Space if !repeat => {
                    self.pending_pointer = None;
                    self.notice = None;
                    return self.reorder.start_keyboard(item);
                }
                Key::ArrowDown => self.order().get(index + 1),
                Key::ArrowUp => index
                    .checked_sub(1)
                    .and_then(|previous| self.order().get(previous)),
                Key::Home => self.order().first(),
                Key::End => self.order().last(),
                _ => None,
            };
            destination
                .copied()
                .map_or_else(Vec::new, |id| self.set_focused(Some(id)))
        }
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        hovered_index: Option<usize>,
    ) -> Vec<Effect> {
        let hovered_index = hovered_index.filter(|&index| index < self.order().len());
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                position,
            } => {
                if let Some(id) = target.filter(|&id| self.is_enabled_button(id)) {
                    let mut effects = self.set_focused(Some(id));
                    self.move_press.pointer_down_into(
                        PointerButton::Primary,
                        Some(id),
                        &mut effects,
                    );
                    effects
                } else if let Some(id) = target.filter(|id| self.order().contains(id)) {
                    let mut effects = self.cancel_reorder();
                    self.move_press.cancel_into(&mut effects);
                    self.pending_pointer = Some((id, *position));
                    effects
                } else if !target.is_some_and(|id| self.contains(id)) {
                    self.set_focused(None)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                let mut effects = Vec::new();
                if let Some((item, start)) = self.pending_pointer
                    && (position.x - start.x).hypot(position.y - start.y) >= 4.0
                {
                    self.pending_pointer = None;
                    self.notice = None;
                    effects.extend(self.set_focused(Some(item)));
                    effects.extend(self.reorder.start_pointer(item));
                }
                if self.is_pointer_reordering()
                    && let Some(index) = hovered_index
                {
                    effects.extend(self.preview_move(index));
                }
                effects
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let pending = self.pending_pointer.take().map(|(id, _)| id);
                if self.is_pointer_reordering() {
                    if let Some(index) = hovered_index {
                        let mut effects = self.preview_move(index);
                        effects.extend(self.commit_reorder());
                        effects
                    } else {
                        self.cancel_reorder()
                    }
                } else if let Some(id) = pending.filter(|&id| *target == Some(id)) {
                    self.set_focused(Some(id))
                } else {
                    let effects = self.move_press.pointer_up(PointerButton::Primary, *target);
                    self.activate_button_press(effects)
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            }
            | InputEvent::WindowFocused(false) => {
                let mut effects = self.cancel_reorder();
                self.move_press.cancel_into(&mut effects);
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.meta => {
                self.keyboard_step(key, *repeat)
            }
            InputEvent::KeyUp { key } => {
                let effects = self.move_press.key_up(key);
                self.activate_button_press(effects)
            }
            InputEvent::SemanticAction { target, action } if self.is_enabled_button(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut effects = self.move_press.cancel();
                        self.move_by_button(*target, &mut effects);
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction {
                target,
                action: SemanticAction::Focus | SemanticAction::Click,
            } if self.order().contains(target) => self.set_focused(Some(*target)),
            _ => Vec::new(),
        }
    }

    pub fn status_text(&self) -> String {
        let position = |id| {
            Some((
                self.item(id)?.label.as_str(),
                self.index_of(id)? + 1,
                self.order().len(),
            ))
        };
        if let Some((label, index, total)) = self.active_item().and_then(position) {
            return format!("Moving {label}, position {index} of {total}.");
        }
        match self.notice {
            Some(ReorderNotice::Moved(id)) => position(id)
                .map(|(label, index, total)| {
                    format!("Moved {label} to position {index} of {total}.")
                })
                .unwrap_or_default(),
            Some(ReorderNotice::Canceled) => "Move canceled.".into(),
            None if self.move_buttons.is_some() => "Drag or use the move buttons.".into(),
            None => "Drag or use Space and the arrow keys.".into(),
        }
    }

    pub fn list_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.list_id, Role::Listbox, label)
            .with_bounds(bounds)
            .with_children(self.order().iter().copied())
    }

    pub fn item_semantics(&self, id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        let item = self.item(id)?;
        Some(
            SemanticsNode::new(id, Role::ListboxOption, item.label.clone())
                .with_bounds(bounds)
                .with_selected(self.selected == Some(id))
                .with_pos_in_set(self.index_of(id)? + 1)
                .with_set_size(self.order().len()),
        )
    }

    pub fn move_button_semantics(&self, id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        let direction = self.move_direction(id)?;
        let label = if direction < 0 {
            "Move up"
        } else {
            "Move down"
        };
        Some(
            SemanticsNode::new(id, Role::Button, label)
                .with_bounds(bounds)
                .with_disabled(self.move_destination(direction).is_none())
                .with_controls([self.id()]),
        )
    }

    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        list_bounds: Rect,
        item_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.order().len() + 1);
        nodes.push(self.list_semantics(label, list_bounds));
        for (index, &id) in self.order().iter().enumerate() {
            if let Some(node) =
                self.item_semantics(id, item_bounds.get(index).copied().unwrap_or(list_bounds))
            {
                nodes.push(node);
            }
        }
        nodes
    }
}

#[cfg(test)]
mod sortable_tests {
    use super::*;

    #[test]
    fn sortable_pointer_moves_are_provisional_and_actions_commit_one_change() {
        let [list_id, first, second, third, up, down] = [1, 2, 3, 4, 5, 6].map(NodeId);
        let mut list = SortableList::new(
            list_id,
            vec![
                SortableItem::new(first, "First"),
                SortableItem::new(second, "Second"),
                SortableItem::new(third, "Third"),
            ],
        )
        .with_move_buttons(up, down);
        assert_eq!(list.tab_order().collect::<Vec<_>>(), [first, down]);
        let press = |target| InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(target),
            position: Point::default(),
        };
        let release = |target| InputEvent::PointerUp {
            button: PointerButton::Primary,
            target: Some(target),
            position: Point::default(),
        };
        let pointer_move = InputEvent::PointerMoved {
            position: Point { x: 0.0, y: 12.0 },
            target: Some(second),
        };
        let reorder = |effects: &[Effect]| {
            effects
                .iter()
                .filter(|effect| matches!(effect, Effect::Reordered { .. }))
                .count()
        };

        assert!(list.handle_event(&press(second), Some(1)).is_empty());
        assert_eq!(list.selected(), Some(first));
        list.handle_event(&release(third), Some(2));
        assert_eq!(list.selected(), Some(first));
        list.handle_event(&press(second), Some(1));
        list.handle_event(&release(second), Some(1));
        assert_eq!(list.selected(), Some(second));
        assert!(!list.is_reordering());

        list.handle_event(&press(second), Some(1));
        let preview = list.handle_event(&pointer_move, Some(0));
        assert!(preview.contains(&Effect::CapturePointer(second)));
        assert_eq!(reorder(&preview), 0);
        assert_eq!(list.order(), &[second, first, third]);
        let abort = list.handle_event(&release(second), None);
        assert!(abort.contains(&Effect::ReleasePointer(second)));
        assert_eq!(reorder(&abort), 0);
        assert_eq!(list.order(), &[first, second, third]);
        assert_eq!(list.status_text(), "Move canceled.");

        list.handle_event(&press(second), Some(1));
        list.handle_event(&pointer_move, Some(0));
        let drop = list.handle_event(&release(second), Some(0));
        assert_eq!(reorder(&drop), 1);
        assert!(drop.contains(&Effect::Reordered {
            item: second,
            from: 1,
            to: 0
        }));
        assert_eq!(list.focused(), Some(second));
        assert_eq!(
            list.item_semantics(second, Rect::default())
                .unwrap()
                .pos_in_set,
            Some(1)
        );

        let semantic = |target, action| InputEvent::SemanticAction { target, action };
        assert!(
            list.handle_event(&semantic(up, SemanticAction::Click), None)
                .is_empty()
        );
        assert_eq!(
            reorder(&list.handle_event(&semantic(down, SemanticAction::Click), None)),
            1
        );
        assert_eq!(list.order(), &[first, second, third]);
        list.handle_event(&semantic(up, SemanticAction::Focus), None);
        assert_eq!(
            reorder(&list.handle_event(&semantic(up, SemanticAction::Click), None)),
            1
        );
        assert_eq!(list.focused(), Some(second));
        assert_eq!(list.status_text(), "Moved Second to position 1 of 3.");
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KanbanFocus {
    Card(NodeId),
    Action(NodeId),
}

#[derive(Debug, Clone, Copy)]
enum KanbanNotice {
    Moved(NodeId),
    Canceled,
}

#[derive(Debug, Clone)]
pub struct KanbanBoard {
    board_id: NodeId,
    columns: Vec<KanbanColumn>,
    dnd: CrossContainerDnd,
    focused: Option<KanbanFocus>,
    selected_card: Option<NodeId>,
    move_buttons: Option<[NodeId; 4]>,
    move_press: PressBehavior,
    notice: Option<KanbanNotice>,
}

impl KanbanBoard {
    pub fn new(board_id: NodeId, columns: Vec<KanbanColumn>) -> Self {
        let first = columns
            .iter()
            .filter(|column| !column.disabled)
            .find_map(|column| column.cards.first().map(|card| card.id));
        Self {
            board_id,
            columns,
            dnd: CrossContainerDnd::new().with_capture_on_drag(),
            focused: first.map(KanbanFocus::Card),
            selected_card: first,
            move_buttons: None,
            move_press: PressBehavior::new(),
            notice: None,
        }
    }

    /// Optional single-pointer alternatives in left, right, up, down order.
    pub const fn with_move_buttons(mut self, ids: [NodeId; 4]) -> Self {
        self.move_buttons = Some(ids);
        self
    }

    pub const fn move_button_ids(&self) -> Option<[NodeId; 4]> {
        self.move_buttons
    }

    pub const fn id(&self) -> NodeId {
        self.board_id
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

    pub fn drop_target(&self) -> Option<DropTarget> {
        self.dnd.drop_target()
    }

    pub const fn focused_card(&self) -> Option<NodeId> {
        match self.focused {
            Some(KanbanFocus::Card(id)) => Some(id),
            _ => None,
        }
    }

    pub const fn focused(&self) -> Option<NodeId> {
        match self.focused {
            Some(KanbanFocus::Card(id) | KanbanFocus::Action(id)) => Some(id),
            None => None,
        }
    }

    pub const fn selected_card(&self) -> Option<NodeId> {
        self.selected_card
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.locate_card(id).is_some()
            || self
                .move_buttons
                .is_some_and(|buttons| buttons.contains(&id))
    }

    pub fn is_move_pressed(&self, id: NodeId) -> bool {
        self.move_press.is_pressed(id)
    }

    pub fn move_pressed(&self) -> Option<NodeId> {
        self.move_press.pressed()
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.columns
            .iter()
            .filter(|column| !column.disabled)
            .filter_map(|column| {
                self.selected_card
                    .filter(|&id| column.cards.iter().any(|card| card.id == id))
                    .or_else(|| column.cards.first().map(|card| card.id))
            })
            .chain(
                self.move_buttons
                    .into_iter()
                    .flatten()
                    .filter(|&id| self.action_target(id).is_some()),
            )
    }

    pub fn set_focused_card(&mut self, card_id: Option<NodeId>) -> Vec<Effect> {
        self.set_focused(card_id.filter(|&id| self.enabled_card(id).is_some()))
    }

    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        let target = id.and_then(|id| {
            if self.enabled_card(id).is_some() {
                Some(KanbanFocus::Card(id))
            } else if self.action_target(id).is_some() {
                Some(KanbanFocus::Action(id))
            } else {
                None
            }
        });
        if target == self.focused && target.is_some() {
            return Vec::new();
        }
        let mut effects = self.cancel_interaction();
        self.update_focus(target, &mut effects);
        effects
    }

    fn update_focus(&mut self, focus: Option<KanbanFocus>, effects: &mut Vec<Effect>) {
        if self.focused == focus {
            return;
        }
        self.focused = focus;
        if let Some(KanbanFocus::Card(card)) = focus
            && self.selected_card != Some(card)
        {
            self.selected_card = Some(card);
            effects.push(Effect::SelectionChanged(vec![card]));
        }
        effects.push(self.focused().map_or(Effect::ClearFocus, Effect::SetFocus));
        effects.push(Effect::RequestRedraw);
    }

    pub fn cancel_interaction(&mut self) -> Vec<Effect> {
        if self.is_dragging() {
            self.notice = Some(KanbanNotice::Canceled);
        }
        let mut effects = self.dnd.cancel();
        self.move_press.cancel_into(&mut effects);
        effects
    }

    pub fn locate_card(&self, card: NodeId) -> Option<(usize, usize)> {
        self.columns
            .iter()
            .enumerate()
            .find_map(|(column_index, column)| {
                column
                    .cards
                    .iter()
                    .position(|item| item.id == card)
                    .map(|index| (column_index, index))
            })
    }

    fn enabled_card(&self, card: NodeId) -> Option<(usize, usize)> {
        self.locate_card(card)
            .filter(|&(column, _)| !self.columns[column].disabled)
    }

    fn descriptors(&self) -> Vec<ContainerDescriptor> {
        self.columns
            .iter()
            .map(|column| ContainerDescriptor {
                id: column.container_id,
                item_count: column.cards.len(),
                disabled: column.disabled,
            })
            .collect()
    }

    fn resolve_target(&self, source: usize, target: DropTarget) -> Option<(usize, usize)> {
        let dest = self
            .columns
            .iter()
            .position(|column| column.container_id == target.container && !column.disabled)?;
        let len = self.columns[dest]
            .cards
            .len()
            .saturating_sub(usize::from(source == dest));
        let index = match target.position {
            DropPosition::AtIndex(index) => index.min(len),
            DropPosition::Append => len,
            DropPosition::IntoItem(_) => return None,
        };
        Some((dest, index))
    }

    fn normalized_pointer_target(&self, target: Option<DropTarget>) -> Option<DropTarget> {
        let target = target?;
        let (src, _) = self.enabled_card(self.dnd.pointer_source()?)?;
        let (_, index) = self.resolve_target(src, target)?;
        Some(DropTarget {
            position: DropPosition::AtIndex(index),
            ..target
        })
    }

    fn action_index(&self, id: NodeId) -> Option<usize> {
        self.move_buttons?
            .into_iter()
            .position(|button| button == id)
    }

    fn action_target(&self, id: NodeId) -> Option<DropTarget> {
        if self.is_dragging() {
            return None;
        }
        let (column, index) = self.enabled_card(self.selected_card?)?;
        let (dest, to) = match self.action_index(id)? {
            0 => {
                let dest = (0..column).rev().find(|&i| !self.columns[i].disabled)?;
                (dest, index.min(self.columns[dest].cards.len()))
            }
            1 => {
                let dest = (column + 1..self.columns.len()).find(|&i| !self.columns[i].disabled)?;
                (dest, index.min(self.columns[dest].cards.len()))
            }
            2 => (column, index.checked_sub(1)?),
            _ if index + 1 < self.columns[column].cards.len() => (column, index + 1),
            _ => return None,
        };
        Some(DropTarget {
            container: self.columns[dest].container_id,
            position: DropPosition::AtIndex(to),
        })
    }

    fn apply_outcome(&mut self, outcome: CrossDropOutcome, effects: &mut Vec<Effect>) -> bool {
        let Some((source, from)) = self.enabled_card(outcome.item) else {
            return false;
        };
        let Some((dest, to)) = self.resolve_target(source, outcome.to) else {
            return false;
        };
        if self.columns[source].container_id != outcome.from_container
            || from != outcome.from_index
            || (source == dest && from == to)
        {
            return false;
        }
        let position = DropPosition::AtIndex(to);
        let moved = if source == dest {
            apply_same_container_move(&mut self.columns[source].cards, from, position)
        } else if source < dest {
            let (left, right) = self.columns.split_at_mut(dest);
            apply_cross_container_transfer(
                &mut left[source].cards,
                &mut right[0].cards,
                from,
                position,
            )
        } else {
            let (left, right) = self.columns.split_at_mut(source);
            apply_cross_container_transfer(
                &mut right[0].cards,
                &mut left[dest].cards,
                from,
                position,
            )
        };
        if moved {
            self.notice = Some(KanbanNotice::Moved(outcome.item));
            if let Some(KanbanFocus::Action(id)) = self.focused
                && self.action_target(id).is_none()
            {
                self.update_focus(Some(KanbanFocus::Card(outcome.item)), effects);
            }
        }
        moved
    }

    fn finish_drop(
        &mut self,
        result: (Option<CrossDropOutcome>, Vec<Effect>),
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        let (outcome, mut effects) = result;
        let applied = outcome.filter(|&out| self.apply_outcome(out, &mut effects));
        if applied.is_none() {
            effects.retain(|effect| !matches!(effect, Effect::Reordered { .. }));
        }
        (applied, effects)
    }

    fn activate_button(
        &mut self,
        id: NodeId,
        effects: &mut Vec<Effect>,
    ) -> Option<CrossDropOutcome> {
        let item = self.selected_card?;
        let (column, from_index) = self.enabled_card(item)?;
        let to = self.action_target(id)?;
        self.dnd.cancel();
        let outcome = CrossDropOutcome {
            item,
            from_container: self.columns[column].container_id,
            from_index,
            to,
        };
        if !self.apply_outcome(outcome, effects) {
            return None;
        }
        if outcome.from_container == to.container
            && let DropPosition::AtIndex(index) = to.position
        {
            effects.push(Effect::Reordered {
                item,
                from: from_index,
                to: index,
            });
        }
        effects.push(Effect::RequestRedraw);
        Some(outcome)
    }

    fn finish_button_press(
        &mut self,
        mut effects: Vec<Effect>,
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        let id = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        });
        let outcome = id.and_then(|id| self.activate_button(id, &mut effects));
        (outcome, effects)
    }

    pub fn pointer_down(
        &mut self,
        button: PointerButton,
        card_id: NodeId,
        position: Point,
    ) -> Vec<Effect> {
        if button != PointerButton::Primary {
            return Vec::new();
        }
        let Some((column, index)) = self.enabled_card(card_id) else {
            return Vec::new();
        };
        let mut effects = self.cancel_interaction();
        effects.extend(self.dnd.pointer_down(
            button,
            card_id,
            self.columns[column].container_id,
            index,
            position,
        ));
        effects
    }

    pub fn pointer_move(
        &mut self,
        position: Point,
        hovered_target: Option<DropTarget>,
    ) -> Vec<Effect> {
        let pending = self.dnd.pending_pointer_item();
        let target = self.normalized_pointer_target(hovered_target);
        let mut effects = self.dnd.pointer_move(position, target);
        if let Some(item) = pending
            && self.is_dragging()
        {
            self.notice = None;
            self.update_focus(Some(KanbanFocus::Card(item)), &mut effects);
        }
        effects
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        self.pointer_up_at(button, self.drop_target())
    }

    fn pointer_up_at(
        &mut self,
        button: PointerButton,
        target: Option<DropTarget>,
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        let target = self.normalized_pointer_target(target);
        if button == PointerButton::Primary
            && self.dnd.active().is_some_and(|drag| !drag.via_keyboard)
            && target.is_none()
        {
            self.notice = Some(KanbanNotice::Canceled);
        }
        let result = self.dnd.pointer_up_at(button, target);
        self.finish_drop(result)
    }

    pub fn handle_key_down(&mut self, key: &Key) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        if *key == Key::Escape {
            return (None, self.cancel_interaction());
        }
        if self.dnd.active().is_some_and(|drag| !drag.via_keyboard) {
            return (None, Vec::new());
        }
        let focused = self.focused_card().and_then(|id| {
            self.enabled_card(id)
                .map(|(column, index)| (id, column, index))
        });
        if !self.is_dragging() {
            let Some((item, column, index)) = focused else {
                return (None, Vec::new());
            };
            let cards = &self.columns[column].cards;
            let next = match key {
                Key::ArrowUp => index.checked_sub(1).and_then(|i| cards.get(i)),
                Key::ArrowDown => cards.get(index + 1),
                Key::Home => cards.first(),
                Key::End => cards.last(),
                Key::Space | Key::Enter => {
                    let mut effects = self.dnd.cancel();
                    self.notice = None;
                    let (_, start) = self.dnd.handle_key_down(
                        key,
                        Some((item, self.columns[column].container_id, index)),
                        &[],
                    );
                    effects.extend(start);
                    return (None, effects);
                }
                _ => None,
            };
            return (
                None,
                next.map(|card| card.id)
                    .map_or_else(Vec::new, |id| self.set_focused_card(Some(id))),
            );
        }
        let descriptors = self.descriptors();
        let result = self.dnd.handle_key_down(key, None, &descriptors);
        self.finish_drop(result)
    }

    /// Supply the drop target under the physical pointer for move and release events.
    /// A returned outcome is a completed move that the host can persist.
    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        target: Option<DropTarget>,
    ) -> (Option<CrossDropOutcome>, Vec<Effect>) {
        match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: hit,
                position,
            } => {
                if let Some(card) = hit.filter(|&id| self.enabled_card(id).is_some()) {
                    (
                        None,
                        self.pointer_down(PointerButton::Primary, card, *position),
                    )
                } else if let Some(id) = hit.filter(|&id| self.action_target(id).is_some()) {
                    let mut effects = self.set_focused(Some(id));
                    self.move_press.pointer_down_into(
                        PointerButton::Primary,
                        Some(id),
                        &mut effects,
                    );
                    (None, effects)
                } else if !hit.is_some_and(|id| self.contains(id)) {
                    (None, self.set_focused(None))
                } else {
                    (None, Vec::new())
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                (None, self.pointer_move(*position, target))
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target: hit,
                ..
            } => {
                if self.dnd.pointer_source().is_some() {
                    let click = self
                        .dnd
                        .pending_pointer_item()
                        .filter(|id| *hit == Some(*id));
                    let (outcome, mut effects) = self.pointer_up_at(PointerButton::Primary, target);
                    if let Some(id) = click {
                        self.update_focus(Some(KanbanFocus::Card(id)), &mut effects);
                    }
                    (outcome, effects)
                } else {
                    let effects = self.move_press.pointer_up(PointerButton::Primary, *hit);
                    self.finish_button_press(effects)
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            }
            | InputEvent::WindowFocused(false) => (None, self.cancel_interaction()),
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                if let Some(KanbanFocus::Action(id)) = self.focused {
                    (None, self.move_press.key_down(key, *repeat, Some(id)))
                } else if !*repeat || !matches!(key, Key::Enter | Key::Space) {
                    self.handle_key_down(key)
                } else {
                    (None, Vec::new())
                }
            }
            InputEvent::KeyUp { key } => {
                let effects = self.move_press.key_up(key);
                self.finish_button_press(effects)
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Focus | SemanticAction::Click
                    if self.enabled_card(*target).is_some() =>
                {
                    (None, self.set_focused_card(Some(*target)))
                }
                SemanticAction::Focus if self.action_target(*target).is_some() => {
                    (None, self.set_focused(Some(*target)))
                }
                SemanticAction::Click if self.action_target(*target).is_some() => {
                    let mut effects = self.move_press.cancel();
                    let outcome = self.activate_button(*target, &mut effects);
                    (outcome, effects)
                }
                _ => (None, Vec::new()),
            },
            _ => (None, Vec::new()),
        }
    }

    pub fn status_text(&self) -> String {
        if let Some(drag) = self.dnd.active() {
            if let Some(target) = self.drop_target()
                && let Some((source, from)) = self.locate_card(drag.item)
                && let Some((column, index)) = self.resolve_target(source, target)
            {
                return format!(
                    "Moving {} to {}, position {}.",
                    self.columns[source].cards[from].title,
                    self.columns[column].title,
                    index + 1
                );
            }
            return "Release over a column to move.".into();
        }
        match self.notice {
            Some(KanbanNotice::Moved(id)) => self
                .locate_card(id)
                .map(|(column, index)| {
                    let col = &self.columns[column];
                    format!(
                        "Moved {} to {}, position {}.",
                        col.cards[index].title,
                        col.title,
                        index + 1
                    )
                })
                .unwrap_or_default(),
            Some(KanbanNotice::Canceled) => "Move canceled.".into(),
            None if self.move_buttons.is_some() => "Drag a card or use the move buttons.".into(),
            None => "Drag a card or use Space and the arrow keys.".into(),
        }
    }

    pub fn board_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.board_id, Role::Group, label)
            .with_bounds(bounds)
            .with_children(self.columns.iter().map(|column| column.node_id))
    }

    pub fn column_semantics(&self, column: &KanbanColumn, bounds: Rect) -> SemanticsNode {
        let role = if column.cards.is_empty() {
            Role::Region
        } else {
            Role::Listbox
        };
        SemanticsNode::new(column.node_id, role, column.title.clone())
            .with_bounds(bounds)
            .with_disabled(column.disabled)
            .with_children(column.cards.iter().map(|card| card.id))
    }

    pub fn card_semantics(&self, id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        let (column, index) = self.locate_card(id)?;
        let col = &self.columns[column];
        Some(
            SemanticsNode::new(id, Role::ListboxOption, col.cards[index].title.clone())
                .with_bounds(bounds)
                .with_disabled(col.disabled)
                .with_selected(self.selected_card == Some(id))
                .with_pos_in_set(index + 1)
                .with_set_size(col.cards.len()),
        )
    }

    pub fn move_button_semantics(&self, id: NodeId, bounds: Rect) -> Option<SemanticsNode> {
        let label = ["Move left", "Move right", "Move up", "Move down"][self.action_index(id)?];
        Some(
            SemanticsNode::new(id, Role::Button, label)
                .with_bounds(bounds)
                .with_disabled(self.action_target(id).is_none())
                .with_controls([self.id()]),
        )
    }

    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        board_bounds: Rect,
        column_bounds: &[Rect],
    ) -> Vec<SemanticsNode> {
        let mut nodes = vec![self.board_semantics(label, board_bounds)];
        for (index, column) in self.columns.iter().enumerate() {
            let bounds = column_bounds.get(index).copied().unwrap_or(board_bounds);
            nodes.push(self.column_semantics(column, bounds));
            nodes.extend(
                column
                    .cards
                    .iter()
                    .filter_map(|card| self.card_semantics(card.id, bounds)),
            );
        }
        nodes
    }
}

#[cfg(test)]
mod kanban_tests {
    use super::*;

    #[test]
    fn kanban_rejects_invalid_drop_and_uses_move_actions_with_focus_recovery() {
        let [
            board_id,
            first,
            second,
            locked,
            todo,
            disabled,
            done,
            left,
            right,
            up,
            down,
        ] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(NodeId);
        let mut board = KanbanBoard::new(
            board_id,
            vec![
                KanbanColumn::new(
                    ContainerId(1),
                    todo,
                    "To do",
                    vec![
                        KanbanCard::new(first, "First"),
                        KanbanCard::new(second, "Second"),
                    ],
                ),
                KanbanColumn::new(
                    ContainerId(2),
                    disabled,
                    "Locked",
                    vec![KanbanCard::new(locked, "Locked card")],
                )
                .with_disabled(true),
                KanbanColumn::new(ContainerId(3), done, "Done", vec![]),
            ],
        )
        .with_move_buttons([left, right, up, down]);
        assert_eq!(board.tab_order().collect::<Vec<_>>(), [first, right, down]);
        assert!(
            board
                .pointer_down(PointerButton::Secondary, second, Point::default())
                .is_empty()
        );
        assert!(
            board
                .pointer_down(PointerButton::Primary, locked, Point::default())
                .is_empty()
        );
        assert_eq!(board.focused_card(), Some(first));
        let target = DropTarget {
            container: ContainerId(3),
            position: DropPosition::Append,
        };
        let point = Point { x: 16.0, y: 0.0 };
        board.pointer_down(PointerButton::Primary, second, Point::default());
        assert_eq!(board.selected_card(), Some(first));
        assert!(
            board
                .pointer_move(point, Some(target))
                .contains(&Effect::CapturePointer(second))
        );
        assert_eq!(board.selected_card(), Some(second));
        let result = board.handle_event(
            &InputEvent::PointerUp {
                button: PointerButton::Primary,
                target: Some(second),
                position: point,
            },
            Some(DropTarget {
                container: ContainerId(2),
                position: DropPosition::Append,
            }),
        );
        assert!(result.0.is_none());
        assert!(result.1.contains(&Effect::ReleasePointer(second)));
        assert_eq!(board.status_text(), "Move canceled.");
        assert!(board.columns()[2].cards.is_empty());

        board.handle_key_down(&Key::Space);
        board.handle_key_down(&Key::ArrowRight);
        assert_eq!(board.drop_target().unwrap().container, ContainerId(3));
        board.handle_key_down(&Key::Escape);
        assert_eq!(board.locate_card(second), Some((0, 1)));
        board.set_focused(Some(right));
        let (moved, effects) = board.handle_event(
            &InputEvent::SemanticAction {
                target: right,
                action: SemanticAction::Click,
            },
            None,
        );
        assert_eq!(moved.unwrap().to.container, ContainerId(3));
        assert_eq!(board.locate_card(second), Some((2, 0)));
        assert!(effects.contains(&Effect::SetFocus(second)));
        assert_eq!(board.focused_card(), Some(second));
        assert_eq!(board.status_text(), "Moved Second to Done, position 1.");
        assert!(
            board
                .move_button_semantics(right, Rect::default())
                .unwrap()
                .disabled
        );
    }
}
