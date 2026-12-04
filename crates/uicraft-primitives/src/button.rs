//! Primitives `Button`, `ToggleButton`, và `ToggleGroup` chuẩn WAI-ARIA APG:
//! - `Button`: ghép `PressBehavior` + `disabled` + `SemanticAction::Click` / `Focus`.
//! - `ToggleButton`: nút bật/tắt mang trạng thái `aria-pressed` (`CheckedState`).
//! - `ToggleGroup`: nhóm nhiều nút toggle điều hướng bằng `RovingFocus` + `SelectionModel` (`Single` / `Multiple`).
//!
//! Spec: W3C WAI-ARIA APG Button Pattern (Action, Toggle Button, Toggle Group)

use std::borrow::Cow;

use uicraft_behaviors::{
    CheckedState, Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton,
    PressBehavior, Rect, Role, RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel,
    SemanticAction, SemanticsNode,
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
        self.set_disabled(disabled);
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
        let mut effects = if disabled {
            let mut eff = self.set_focused(false);
            eff.extend(self.press.cancel());
            eff
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if effects.is_empty() {
            effects.push(Effect::RequestRedraw);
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
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                if *target == Some(self.id) {
                    let mut eff = self.set_focused(true);
                    self.press
                        .pointer_down_into(PointerButton::Primary, Some(self.id), &mut eff);
                    eff
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if self.focused && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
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

    pub fn is_pressed(&self) -> bool {
        self.button.is_pressed()
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        self.button.set_disabled(disabled)
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        self.button.set_focused(focused)
    }

    pub fn set_toggled(&mut self, toggled: bool) -> Vec<Effect> {
        if self.button.is_disabled() {
            return Vec::new();
        }
        let next = if toggled {
            CheckedState::Checked
        } else {
            CheckedState::Unchecked
        };
        if self.pressed_state == next {
            return Vec::new();
        }
        self.pressed_state = next;
        vec![
            Effect::CheckedChanged {
                target: self.id(),
                state: self.pressed_state,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn toggle(&mut self) -> Vec<Effect> {
        self.set_toggled(!self.is_toggled())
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

    pub fn items(&self) -> &[ToggleGroupItem] {
        &self.items
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id)
    }

    pub fn is_item_disabled(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id && item.disabled)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn is_item_active_press(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn selected_ids(&self) -> Vec<NodeId> {
        self.items
            .iter()
            .filter(|i| self.selection.is_selected(i.id))
            .map(|i| i.id)
            .collect()
    }

    pub fn focus_stop(&self) -> Option<NodeId> {
        self.focused()
            .filter(|id| self.is_enabled(*id))
            .or_else(|| {
                self.items
                    .iter()
                    .find(|item| !item.disabled && self.selection.is_selected(item.id))
                    .map(|item| item.id)
            })
            .or_else(|| {
                self.items
                    .iter()
                    .find(|item| !item.disabled)
                    .map(|item| item.id)
            })
    }

    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        if let Some(target) = id
            && !self.is_enabled(target)
        {
            return Vec::new();
        }
        let mut effects = self.focus.set_focused(id);
        if !effects.is_empty() || id.is_none() {
            self.press.cancel_into(&mut effects);
        }
        effects
    }

    pub fn toggle(&mut self, id: NodeId) -> Vec<Effect> {
        self.toggle_item(id)
    }

    fn is_enabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    fn toggle_item(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.is_enabled(id) {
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
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                match *target {
                    Some(id) if self.is_enabled(id) => {
                        let mut eff = self.set_focused(Some(id));
                        self.press.pointer_down_into(*button, Some(id), &mut eff);
                        eff
                    }
                    Some(id) if self.contains(id) => Vec::new(),
                    _ => {
                        if self.focus.focused().is_some() {
                            self.set_focused(None)
                        } else {
                            self.press.cancel()
                        }
                    }
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let valid = target.filter(|id| self.is_enabled(*id));
                let mut eff = self.press.pointer_up(*button, valid);
                if let Some(id) = valid
                    && eff.contains(&Effect::Activated(id))
                {
                    eff.extend(self.toggle_item(id));
                }
                eff
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                if matches!(key, Key::Enter | Key::Space) {
                    if !*repeat
                        && let Some(id) = self.focus.focused()
                        && self.is_enabled(id)
                    {
                        let mut eff = self.press.cancel();
                        eff.push(Effect::Activated(id));
                        eff.extend(self.toggle_item(id));
                        return eff;
                    }
                    return Vec::new();
                }
                let is_nav = matches!(
                    (self.orientation, key),
                    (Orientation::Horizontal, Key::ArrowLeft | Key::ArrowRight)
                        | (Orientation::Vertical, Key::ArrowUp | Key::ArrowDown)
                        | (_, Key::Home | Key::End)
                );
                if is_nav && self.focus.focused().is_some() {
                    let mut eff = self.press.cancel();
                    self.focus.handle_key_down_into(key, &mut eff);
                    return eff;
                }
                Vec::new()
            }
            InputEvent::SemanticAction { target, action } if self.is_enabled(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut eff = self.set_focused(Some(*target));
                        self.press.cancel_into(&mut eff);
                        eff.push(Effect::Activated(*target));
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

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point};

    #[test]
    fn toggle_button_activates_on_enter_space_release_pointer_and_semantic_actions() {
        let id = NodeId(42);
        let mut toggle = ToggleButton::new(id, false);
        assert!(!toggle.is_toggled());
        assert!(!toggle.is_pressed());
        assert_eq!(toggle.pressed_state(), CheckedState::Unchecked);

        // Pointer down sets focus & live press without toggling until release on same target.
        let down = toggle.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(id),
        });
        assert!(down.contains(&Effect::SetFocus(id)));
        assert!(toggle.is_focused());
        assert!(toggle.is_pressed());
        assert!(!toggle.is_toggled());

        // Dragging away cancels live press without toggling.
        let cancel_up = toggle.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: None,
        });
        assert!(!cancel_up.contains(&Effect::Activated(id)));
        assert!(!toggle.is_pressed());
        assert!(!toggle.is_toggled());

        // Pointer release on target toggles aria-pressed.
        toggle.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(id),
        });
        let up = toggle.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(id),
        });
        assert!(up.contains(&Effect::Activated(id)));
        assert!(up.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Checked,
        }));
        assert!(!toggle.is_pressed());
        assert!(toggle.is_toggled());

        // Enter activates immediately on KeyDown (and ignores repeats).
        let enter_repeat = toggle.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: true,
            modifiers: Modifiers::default(),
        });
        assert!(enter_repeat.is_empty());
        assert!(toggle.is_toggled());

        let enter = toggle.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(enter.contains(&Effect::Activated(id)));
        assert!(enter.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Unchecked,
        }));
        assert!(!toggle.is_toggled());

        // Space shows live press on KeyDown and toggles only on KeyUp (ignoring repeats).
        let space_down = toggle.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!space_down.is_empty());
        assert!(toggle.is_pressed());
        assert!(!toggle.is_toggled());

        assert!(
            toggle
                .handle_event(&InputEvent::KeyDown {
                    key: Key::Space,
                    repeat: true,
                    modifiers: Modifiers::default(),
                })
                .is_empty()
        );
        assert!(!toggle.is_toggled());

        let space_up = toggle.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(space_up.contains(&Effect::Activated(id)));
        assert!(space_up.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Checked,
        }));
        assert!(!toggle.is_pressed());
        assert!(toggle.is_toggled());

        // SemanticAction::Focus and SemanticAction::Click work cleanly.
        let _ = toggle.set_focused(false);
        assert!(!toggle.is_focused());
        let sem_focus = toggle.handle_event(&InputEvent::SemanticAction {
            target: id,
            action: SemanticAction::Focus,
        });
        assert!(sem_focus.contains(&Effect::SetFocus(id)));
        assert!(toggle.is_focused());

        let sem_click = toggle.handle_event(&InputEvent::SemanticAction {
            target: id,
            action: SemanticAction::Click,
        });
        assert!(sem_click.contains(&Effect::Activated(id)));
        assert!(sem_click.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Unchecked,
        }));
        assert!(!toggle.is_toggled());
    }

    #[test]
    fn toggle_button_ignores_modifiers_and_clears_state_when_disabled() {
        let id = NodeId(43);
        let mut toggle = ToggleButton::new(id, false);
        toggle.set_focused(true);

        // Ctrl/Alt/Meta + Enter or Space must be ignored.
        for modifiers in [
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
            for key in [Key::Enter, Key::Space] {
                assert!(
                    toggle
                        .handle_event(&InputEvent::KeyDown {
                            key: key.clone(),
                            repeat: false,
                            modifiers,
                        })
                        .is_empty()
                );
                assert!(!toggle.is_pressed());
                assert!(toggle.handle_event(&InputEvent::KeyUp { key }).is_empty());
                assert!(!toggle.is_toggled());
            }
        }

        // set_toggled emits only on change.
        assert!(toggle.set_toggled(false).is_empty());
        let changed = toggle.set_toggled(true);
        assert!(changed.contains(&Effect::CheckedChanged {
            target: id,
            state: CheckedState::Checked,
        }));
        assert!(changed.contains(&Effect::RequestRedraw));
        assert!(toggle.set_toggled(true).is_empty());

        // Disabling while pressed + focused clears focus & press and rejects all input.
        toggle.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(toggle.is_pressed());
        let disabled_effects = toggle.set_disabled(true);
        assert!(disabled_effects.contains(&Effect::ClearFocus));
        assert!(disabled_effects.contains(&Effect::RequestRedraw));
        assert!(toggle.is_disabled());
        assert!(!toggle.is_focused());
        assert!(!toggle.is_pressed());

        assert!(toggle.set_toggled(false).is_empty());
        assert!(toggle.toggle().is_empty());
        assert!(toggle.set_focused(true).is_empty());
        for event in [
            InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(id),
            },
            InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(id),
            },
            InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            InputEvent::KeyDown {
                key: Key::Space,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            InputEvent::KeyUp { key: Key::Space },
            InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::Focus,
            },
            InputEvent::SemanticAction {
                target: id,
                action: SemanticAction::Click,
            },
        ] {
            assert!(toggle.handle_event(&event).is_empty());
        }
        assert!(toggle.is_toggled());
        assert!(!toggle.is_focused());
        assert!(!toggle.is_pressed());

        let reenabled = toggle.set_disabled(false);
        assert!(reenabled.contains(&Effect::RequestRedraw));
        assert!(!toggle.is_disabled());
    }

    fn toggle_group_fixture() -> (ToggleGroup, [NodeId; 4]) {
        let ids = [NodeId(101), NodeId(102), NodeId(103), NodeId(104)];
        let group = ToggleGroup::new(
            NodeId(100),
            [
                ToggleGroupItem {
                    id: ids[0],
                    label: "Bold".into(),
                    disabled: false,
                },
                ToggleGroupItem {
                    id: ids[1],
                    label: "Italic".into(),
                    disabled: false,
                },
                ToggleGroupItem {
                    id: ids[2],
                    label: "Strike".into(),
                    disabled: true,
                },
                ToggleGroupItem {
                    id: ids[3],
                    label: "Underline".into(),
                    disabled: false,
                },
            ],
            SelectionMode::Multiple,
            Orientation::Horizontal,
        );
        (group, ids)
    }

    #[test]
    fn toggle_group_roving_focus_home_end_and_multi_toggle_independence() {
        let (mut group, [bold, italic, strike, underline]) = toggle_group_fixture();
        assert_eq!(group.id(), NodeId(100));
        assert_eq!(group.orientation(), Orientation::Horizontal);
        assert_eq!(group.items().len(), 4);
        assert!(group.contains(strike));
        assert!(!group.contains(NodeId(999)));
        assert!(group.is_item_disabled(strike));
        assert!(!group.is_item_disabled(bold));
        assert!(!group.is_item_disabled(NodeId(999)));
        assert_eq!(group.focused(), Some(bold));
        assert_eq!(group.focus_stop(), Some(bold));

        // ArrowRight skips disabled Strike and wraps around.
        let key_down = |key| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        group.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(group.focused(), Some(italic));
        group.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(group.focused(), Some(underline));
        group.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(group.focused(), Some(bold));

        // ArrowLeft wraps backward skipping disabled Strike.
        group.handle_event(&key_down(Key::ArrowLeft));
        assert_eq!(group.focused(), Some(underline));
        group.handle_event(&key_down(Key::ArrowLeft));
        assert_eq!(group.focused(), Some(italic));

        // Home and End jump to first and last enabled items.
        group.handle_event(&key_down(Key::End));
        assert_eq!(group.focused(), Some(underline));
        group.handle_event(&key_down(Key::Home));
        assert_eq!(group.focused(), Some(bold));

        // Vertical arrows do not move a horizontal group.
        assert!(group.handle_event(&key_down(Key::ArrowDown)).is_empty());
        assert_eq!(group.focused(), Some(bold));

        // Multi-toggle independence: Space on Bold + Enter on Underline keeps both pressed.
        let space_eff = group.handle_event(&key_down(Key::Space));
        assert!(space_eff.contains(&Effect::Activated(bold)));
        assert!(space_eff.contains(&Effect::CheckedChanged {
            target: bold,
            state: CheckedState::Checked,
        }));
        assert!(group.is_pressed(bold));

        group.handle_event(&key_down(Key::End));
        let enter_eff = group.handle_event(&key_down(Key::Enter));
        assert!(enter_eff.contains(&Effect::Activated(underline)));
        assert!(enter_eff.contains(&Effect::CheckedChanged {
            target: underline,
            state: CheckedState::Checked,
        }));
        assert_eq!(group.selected_ids(), vec![bold, underline]);

        // Clearing focus makes focus_stop fall back to first selected enabled item (`bold`),
        // and unfocused arrow/Home/End/Enter/Space keys are ignored.
        let _ = group.set_focused(None);
        assert_eq!(group.focused(), None);
        assert_eq!(group.focus_stop(), Some(bold));
        for key in [
            Key::ArrowRight,
            Key::ArrowLeft,
            Key::Home,
            Key::End,
            Key::Enter,
            Key::Space,
        ] {
            assert!(group.handle_event(&key_down(key)).is_empty());
        }
        assert_eq!(group.focused(), None);
        assert_eq!(group.selected_ids(), vec![bold, underline]);

        // Untoggling Bold leaves Underline selected so focus_stop resolves to Underline.
        let untoggle = group.toggle(bold);
        assert!(untoggle.contains(&Effect::CheckedChanged {
            target: bold,
            state: CheckedState::Unchecked,
        }));
        assert_eq!(group.selected_ids(), vec![underline]);
        assert_eq!(group.focus_stop(), Some(underline));
    }

    #[test]
    fn toggle_group_guards_pointer_modifiers_semantic_actions_and_disabled_items() {
        let (mut group, [bold, italic, strike, underline]) = toggle_group_fixture();
        let _ = group.set_focused(None);

        // Secondary pointer button is ignored without focusing or pressing.
        assert!(
            group
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Secondary,
                    target: Some(bold),
                })
                .is_empty()
        );
        assert!(
            group
                .handle_event(&InputEvent::PointerUp {
                    position: Point::default(),
                    button: PointerButton::Secondary,
                    target: Some(bold),
                })
                .is_empty()
        );
        assert_eq!(group.focused(), None);
        assert!(!group.is_item_active_press(bold));
        assert!(!group.is_pressed(bold));

        // Primary pointer down focuses and tracks live press without toggling until release on same item.
        group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(italic),
        });
        assert_eq!(group.focused(), Some(italic));
        assert!(group.is_item_active_press(italic));
        assert!(!group.is_pressed(italic));

        // Disabled item ignores PointerDown without clearing existing focus or press.
        assert!(
            group
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(strike),
                })
                .is_empty()
        );
        assert_eq!(group.focused(), Some(italic));
        assert!(group.is_item_active_press(italic));

        // Dragging away or releasing over a disabled item cancels press without toggling.
        let cancel_up = group.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(strike),
        });
        assert!(!cancel_up.contains(&Effect::Activated(italic)));
        assert!(!group.is_item_active_press(italic));
        assert!(!group.is_pressed(italic));

        // WindowFocused(false) cancels active press; releasing on same enabled item toggles.
        group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(italic),
        });
        assert!(group.is_item_active_press(italic));
        assert!(
            !group
                .handle_event(&InputEvent::WindowFocused(false))
                .is_empty()
        );
        assert!(!group.is_item_active_press(italic));

        group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(italic),
        });
        let up = group.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(italic),
        });
        assert!(up.contains(&Effect::Activated(italic)));
        assert!(group.is_pressed(italic));

        // Navigation cancels stale press; modifiers and repeats are ignored.
        group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(italic),
        });
        assert!(group.is_item_active_press(italic));
        group.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(group.focused(), Some(underline));
        assert!(!group.is_item_active_press(italic));

        for modifiers in [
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
            for key in [Key::Enter, Key::Space, Key::ArrowLeft, Key::Home, Key::End] {
                assert!(
                    group
                        .handle_event(&InputEvent::KeyDown {
                            key,
                            repeat: false,
                            modifiers,
                        })
                        .is_empty()
                );
            }
        }
        for key in [Key::Enter, Key::Space] {
            assert!(
                group
                    .handle_event(&InputEvent::KeyDown {
                        key,
                        repeat: true,
                        modifiers: Modifiers::default(),
                    })
                    .is_empty()
            );
        }
        assert_eq!(group.focused(), Some(underline));
        assert!(!group.is_pressed(underline));

        // Disabled & unknown items are ignored by set_focused, toggle, and SemanticAction.
        assert!(group.set_focused(Some(strike)).is_empty());
        assert!(group.set_focused(Some(NodeId(999))).is_empty());
        assert!(group.toggle(strike).is_empty());
        assert!(group.toggle(NodeId(999)).is_empty());
        for target in [strike, NodeId(999)] {
            for action in [SemanticAction::Focus, SemanticAction::Click] {
                assert!(
                    group
                        .handle_event(&InputEvent::SemanticAction { target, action })
                        .is_empty()
                );
            }
        }
        assert!(!group.is_pressed(strike));

        // SemanticAction::Focus and SemanticAction::Click work on enabled items.
        let sem_focus = group.handle_event(&InputEvent::SemanticAction {
            target: bold,
            action: SemanticAction::Focus,
        });
        assert!(sem_focus.contains(&Effect::SetFocus(bold)));
        assert_eq!(group.focused(), Some(bold));
        assert!(!group.is_pressed(bold));

        let sem_click = group.handle_event(&InputEvent::SemanticAction {
            target: underline,
            action: SemanticAction::Click,
        });
        assert!(sem_click.contains(&Effect::SetFocus(underline)));
        assert!(sem_click.contains(&Effect::Activated(underline)));
        assert!(sem_click.contains(&Effect::CheckedChanged {
            target: underline,
            state: CheckedState::Checked,
        }));
        assert_eq!(group.focused(), Some(underline));
        assert_eq!(group.selected_ids(), vec![italic, underline]);

        // PointerDown outside clears focus and press cleanly.
        group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(bold),
        });
        assert!(group.is_item_active_press(bold));
        let outside = group.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(outside.contains(&Effect::ClearFocus));
        assert_eq!(group.focused(), None);
        assert!(!group.is_item_active_press(bold));
    }
}
