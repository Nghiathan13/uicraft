//! Primitives `Button`, `ToggleButton`, và `ToggleGroup` chuẩn WAI-ARIA APG:
//! - `Button`: ghép `PressBehavior` + `disabled` + `SemanticAction::Click` / `Focus`.
//! - `ToggleButton`: nút bật/tắt mang trạng thái `aria-pressed` (`CheckedState`).
//! - `ToggleGroup`: nhóm nhiều nút toggle điều hướng bằng `RovingFocus` + `SelectionModel` (`Single` / `Multiple`).
//!
//! Spec: W3C WAI-ARIA APG Button Pattern (Action, Toggle Button, Toggle Group)

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PressBehavior, Rect,
    Role, RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction,
    SemanticsNode,
};

/// Nút bấm chuẩn WAI-ARIA APG (`Space` kích hoạt lúc nhả phím, `Enter` kích hoạt ngay, hủy khi blur).
#[derive(Debug, Clone)]
pub struct Button {
    id: NodeId,
    disabled: bool,
    focused: bool,
    press: PressBehavior,
}

impl Button {
    pub fn new(id: NodeId) -> Self {
        Self {
            id,
            disabled: false,
            focused: false,
            press: PressBehavior::new(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_pressed(self.id)
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        self.disabled = disabled;
        let mut effects = vec![Effect::RequestRedraw];
        if disabled {
            self.focused = false;
            effects.extend(self.press.cancel());
        }
        effects
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            let mut eff = self.press.cancel();
            eff.push(Effect::ClearFocus);
            eff.push(Effect::RequestRedraw);
            eff
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                if *target == Some(self.id) {
                    let mut eff = self.set_focused(true);
                    eff.extend(self.press.pointer_down(*button, Some(self.id)));
                    eff
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown { key, repeat, .. } if self.focused => {
                if matches!(key, Key::Enter) && !*repeat {
                    vec![Effect::Activated(self.id), Effect::RequestRedraw]
                } else {
                    self.press.key_down(key, *repeat, Some(self.id))
                }
            }
            InputEvent::KeyUp { key } if self.focused => self.press.key_up(key),
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Click => vec![Effect::Activated(self.id), Effect::RequestRedraw],
                SemanticAction::Focus => self.set_focused(true),
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::Button`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
    }
}

/// Nút bật/tắt chuẩn WAI-ARIA APG (`Role::Button` + `aria-pressed`).
#[derive(Debug, Clone)]
pub struct ToggleButton {
    button: Button,
    pressed_state: CheckedState,
}

impl ToggleButton {
    pub fn new(id: NodeId, initial_pressed: bool) -> Self {
        Self {
            button: Button::new(id),
            pressed_state: if initial_pressed {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            },
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.with_disabled(disabled);
        self
    }

    pub const fn id(&self) -> NodeId {
        self.button.id()
    }

    pub const fn pressed_state(&self) -> CheckedState {
        self.pressed_state
    }

    pub const fn is_toggled(&self) -> bool {
        matches!(self.pressed_state, CheckedState::Checked)
    }

    pub const fn is_disabled(&self) -> bool {
        self.button.is_disabled()
    }

    pub const fn is_focused(&self) -> bool {
        self.button.is_focused()
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        self.button.set_focused(focused)
    }

    pub fn toggle(&mut self) -> Vec<Effect> {
        if self.button.is_disabled() {
            return Vec::new();
        }
        self.pressed_state = match self.pressed_state {
            CheckedState::Checked => CheckedState::Unchecked,
            CheckedState::Unchecked | CheckedState::Indeterminate => CheckedState::Checked,
        };
        vec![
            Effect::CheckedChanged {
                target: self.id(),
                state: self.pressed_state,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = self.button.handle_event(event);
        if effects.contains(&Effect::Activated(self.id())) {
            effects.extend(self.toggle());
        }
        effects
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::Button` + `aria-pressed`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        self.button
            .semantics_node(label, bounds)
            .with_pressed(self.pressed_state)
    }
}

/// Một mục trong [`ToggleGroup`].
#[derive(Debug, Clone)]
pub struct ToggleGroupItem {
    pub id: NodeId,
    pub label: Cow<'static, str>,
    pub disabled: bool,
}

/// Nhóm nhiều nút toggle (`Single` hoặc `Multiple`) điều hướng bằng `RovingFocus` + `SelectionModel`.
#[derive(Debug, Clone)]
pub struct ToggleGroup {
    group_id: NodeId,
    items: Vec<ToggleGroupItem>,
    orientation: Orientation,
    focus: RovingFocus,
    selection: SelectionModel,
    press: PressBehavior,
}

impl ToggleGroup {
    pub fn new(
        group_id: NodeId,
        items: impl IntoIterator<Item = ToggleGroupItem>,
        mode: SelectionMode,
        orientation: Orientation,
    ) -> Self {
        let items: Vec<ToggleGroupItem> = items.into_iter().collect();
        let focus_items = items
            .iter()
            .map(|i| FocusItem {
                id: i.id,
                disabled: i.disabled,
            })
            .collect();
        let first_enabled = items.iter().find(|i| !i.disabled).map(|i| i.id);
        let mut focus = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation,
                loop_navigation: true,
            },
        );
        let _ = focus.set_focused(first_enabled);
        Self {
            group_id,
            items,
            orientation,
            focus,
            selection: SelectionModel::new(mode, true),
            press: PressBehavior::new(),
        }
    }

    pub const fn id(&self) -> NodeId {
        self.group_id
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn selected_ids(&self) -> Vec<NodeId> {
        self.items
            .iter()
            .filter(|i| self.selection.is_selected(i.id))
            .map(|i| i.id)
            .collect()
    }

    fn is_disabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .find(|i| i.id == id)
            .is_none_or(|i| i.disabled)
    }

    fn toggle_item(&mut self, id: NodeId) -> Vec<Effect> {
        if self.is_disabled(id) {
            return Vec::new();
        }
        let mut eff = self.selection.toggle(id);
        let state = if self.selection.is_selected(id) {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        };
        eff.push(Effect::CheckedChanged { target: id, state });
        eff
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                if let Some(id) = *target
                    && !self.is_disabled(id)
                {
                    let mut eff = self.focus.set_focused(Some(id));
                    eff.extend(self.press.pointer_down(*button, Some(id)));
                    return eff;
                }
                Vec::new()
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut eff = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && eff.contains(&Effect::Activated(id))
                {
                    eff.extend(self.toggle_item(id));
                }
                eff
            }
            InputEvent::KeyDown { key, repeat, .. } => {
                if matches!(key, Key::Enter | Key::Space)
                    && !*repeat
                    && let Some(id) = self.focus.focused()
                {
                    return self.toggle_item(id);
                }
                self.focus.handle_key_down(key)
            }
            InputEvent::SemanticAction { target, action } => {
                if self.is_disabled(*target) {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => self.focus.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut eff = self.focus.set_focused(Some(*target));
                        eff.extend(self.toggle_item(*target));
                        eff
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    /// Xuất danh sách `SemanticsNode` gồm container `Role::Group` và các nút `Role::Button` (`aria-pressed`).
    pub fn semantics_nodes(
        &self,
        group_label: impl Into<Cow<'static, str>>,
        group_bounds: Rect,
        item_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.items.len() + 1);
        nodes.push(
            SemanticsNode::new(self.group_id, Role::Group, group_label)
                .with_bounds(group_bounds)
                .with_orientation(self.orientation)
                .with_children(self.items.iter().map(|i| i.id)),
        );
        for item in &self.items {
            let pressed = if self.selection.is_selected(item.id) {
                CheckedState::Checked
            } else {
                CheckedState::Unchecked
            };
            nodes.push(
                SemanticsNode::new(item.id, Role::Button, item.label.clone())
                    .with_bounds(item_bounds(item.id))
                    .with_disabled(item.disabled)
                    .with_pressed(pressed),
            );
        }
        nodes
    }
}
