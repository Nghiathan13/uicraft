//! Primitive `RadioGroup`: Ghép `RovingFocus` + `SelectionModel::Single` + `PressBehavior`.
//! Theo chuẩn WAI-ARIA APG: Nhấn phím mũi tên (`←/→/↑/↓`) vừa di chuyển focus vừa **chọn ngay**
//! mục radio đó; nhấn `Tab` khi chưa focus sẽ vào đúng mục đang được chọn.
//!
//! Spec: W3C WAI-ARIA APG Radio Group Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct RadioGroup {
    items: Vec<FocusItem>,
    orientation: Orientation,
    focus: RovingFocus,
    selection: SelectionModel,
    press: PressBehavior,
}

impl RadioGroup {
    pub fn new(items: Vec<FocusItem>, orientation: Orientation, initial: Option<NodeId>) -> Self {
        let first_valid = initial
            .filter(|id| items.iter().any(|i| i.id == *id && !i.disabled))
            .or_else(|| items.iter().find(|i| !i.disabled).map(|i| i.id));

        Self {
            orientation,
            focus: RovingFocus::new(
                items.clone(),
                RovingFocusOptions {
                    orientation,
                    loop_navigation: true,
                },
            ),
            items,
            selection: SelectionModel::new(SelectionMode::Single, false).with_initial(first_valid),
            press: PressBehavior::new(),
        }
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn items(&self) -> &[FocusItem] {
        &self.items
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id)
    }

    pub fn is_disabled(&self, id: NodeId) -> bool {
        self.items.iter().any(|item| item.id == id && item.disabled)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.focus.focused() == Some(id)
    }

    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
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

    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.is_enabled(id) {
            return Vec::new();
        }
        self.selection.select(id)
    }

    fn is_enabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                match *target {
                    Some(id) if self.is_enabled(id) => {
                        let mut effects = self.set_focused(Some(id));
                        effects.extend(self.press.pointer_down(*button, Some(id)));
                        effects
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
                let mut effects = self.press.pointer_up(*button, valid);
                if let Some(id) = valid
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.selection.select(id));
                }
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => match key {
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
                    if self.focus.focused().is_some()
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.meta =>
                {
                    // Chuẩn RadioGroup: cả 4 phím mũi tên đều điều hướng và tự động chọn mục mới.
                    let nav_key = match (self.orientation, key) {
                        (Orientation::Horizontal, Key::ArrowUp) => Key::ArrowLeft,
                        (Orientation::Horizontal, Key::ArrowDown) => Key::ArrowRight,
                        (Orientation::Vertical, Key::ArrowLeft) => Key::ArrowUp,
                        (Orientation::Vertical, Key::ArrowRight) => Key::ArrowDown,
                        (_, other) => other.clone(),
                    };
                    let mut effects = self.press.cancel();
                    self.focus.handle_key_down_into(&nav_key, &mut effects);
                    if let Some(focused) = self.focus.focused() {
                        effects.extend(self.selection.select(focused));
                    }
                    effects
                }
                Key::Tab if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                    if self.focus.focused().is_none() {
                        self.set_focused(self.selection.first_selected())
                    } else {
                        Vec::new()
                    }
                }
                Key::Space
                    if self.focus.focused().is_some()
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.meta =>
                {
                    let focused = self.focus.focused().filter(|id| self.is_enabled(*id));
                    self.press.key_down(key, *repeat, focused)
                }
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key: Key::Space } => {
                let mut effects = self.press.key_up(&Key::Space);
                if let Some(id) = self.focus.focused()
                    && self.is_enabled(id)
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.selection.select(id));
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if self.is_enabled(*target) => {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut effects = self.set_focused(Some(*target));
                        effects.push(Effect::Activated(*target));
                        effects.extend(self.selection.select(*target));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point};

    fn key_down(key: Key) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn radio_group_arrows_move_and_select_skipping_disabled() {
        let mut rg = RadioGroup::new(
            vec![
                FocusItem::enabled(NodeId(1)),
                FocusItem::disabled(NodeId(2)),
                FocusItem::enabled(NodeId(3)),
            ],
            Orientation::Vertical,
            None,
        );
        assert_eq!(rg.selected(), Some(NodeId(1)));

        rg.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(rg.focused(), Some(NodeId(1)));

        let effects = rg.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(rg.focused(), Some(NodeId(3)));
        assert_eq!(rg.selected(), Some(NodeId(3)));
        assert!(effects.contains(&Effect::SelectionChanged(vec![NodeId(3)])));
    }

    #[test]
    fn vertical_group_supports_all_four_arrows_with_wrap_and_disabled_skip() {
        let mut rg = RadioGroup::new(
            vec![
                FocusItem::enabled(NodeId(1)),
                FocusItem::enabled(NodeId(2)),
                FocusItem::disabled(NodeId(3)),
                FocusItem::enabled(NodeId(4)),
            ],
            Orientation::Vertical,
            Some(NodeId(1)),
        );
        assert_eq!(rg.orientation(), Orientation::Vertical);
        assert_eq!(rg.items().len(), 4);
        assert!(rg.contains(NodeId(3)));
        assert!(!rg.contains(NodeId(99)));
        assert!(rg.is_disabled(NodeId(3)));
        assert!(!rg.is_disabled(NodeId(1)));

        // Unfocused group ignores arrow keys.
        assert!(rg.handle_event(&key_down(Key::ArrowRight)).is_empty());
        assert!(rg.handle_event(&key_down(Key::ArrowDown)).is_empty());
        assert_eq!(rg.focused(), None);
        assert_eq!(rg.selected(), Some(NodeId(1)));

        rg.handle_event(&key_down(Key::Tab));
        assert_eq!(rg.focused(), Some(NodeId(1)));

        // ArrowRight behaves like ArrowDown (skipping disabled NodeId(3) and wrapping).
        rg.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(rg.focused(), Some(NodeId(2)));
        assert_eq!(rg.selected(), Some(NodeId(2)));

        rg.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(rg.focused(), Some(NodeId(4)));
        assert_eq!(rg.selected(), Some(NodeId(4)));

        rg.handle_event(&key_down(Key::ArrowDown));
        assert_eq!(rg.focused(), Some(NodeId(1)));
        assert_eq!(rg.selected(), Some(NodeId(1)));

        // ArrowLeft and ArrowUp move backward, wrap, and skip disabled NodeId(3).
        rg.handle_event(&key_down(Key::ArrowLeft));
        assert_eq!(rg.focused(), Some(NodeId(4)));
        assert_eq!(rg.selected(), Some(NodeId(4)));

        rg.handle_event(&key_down(Key::ArrowUp));
        assert_eq!(rg.focused(), Some(NodeId(2)));
        assert_eq!(rg.selected(), Some(NodeId(2)));

        rg.handle_event(&key_down(Key::ArrowLeft));
        assert_eq!(rg.focused(), Some(NodeId(1)));
        assert_eq!(rg.selected(), Some(NodeId(1)));
    }

    #[test]
    fn horizontal_group_supports_all_four_arrows_with_wrap_and_disabled_skip() {
        let mut rg = RadioGroup::new(
            vec![
                FocusItem::enabled(NodeId(10)),
                FocusItem::disabled(NodeId(11)),
                FocusItem::enabled(NodeId(12)),
            ],
            Orientation::Horizontal,
            Some(NodeId(10)),
        );
        assert_eq!(rg.orientation(), Orientation::Horizontal);

        rg.handle_event(&key_down(Key::Tab));
        assert_eq!(rg.focused(), Some(NodeId(10)));

        // ArrowDown -> ArrowRight (skips disabled 11 -> 12).
        rg.handle_event(&key_down(Key::ArrowDown));
        assert_eq!(rg.focused(), Some(NodeId(12)));
        assert_eq!(rg.selected(), Some(NodeId(12)));

        // ArrowRight wraps to 10.
        rg.handle_event(&key_down(Key::ArrowRight));
        assert_eq!(rg.focused(), Some(NodeId(10)));
        assert_eq!(rg.selected(), Some(NodeId(10)));

        // ArrowUp -> ArrowLeft (wraps to 12).
        rg.handle_event(&key_down(Key::ArrowUp));
        assert_eq!(rg.focused(), Some(NodeId(12)));
        assert_eq!(rg.selected(), Some(NodeId(12)));

        // ArrowLeft -> 10.
        rg.handle_event(&key_down(Key::ArrowLeft));
        assert_eq!(rg.focused(), Some(NodeId(10)));
        assert_eq!(rg.selected(), Some(NodeId(10)));
    }

    #[test]
    fn enter_ignored_space_guarded_by_modifiers_and_semantic_actions_checked() {
        let mut rg = RadioGroup::new(
            vec![
                FocusItem::enabled(NodeId(1)),
                FocusItem::disabled(NodeId(2)),
                FocusItem::enabled(NodeId(3)),
            ],
            Orientation::Vertical,
            Some(NodeId(1)),
        );

        // set_focused ignores disabled and unknown items.
        assert!(rg.set_focused(Some(NodeId(2))).is_empty());
        assert!(rg.set_focused(Some(NodeId(99))).is_empty());
        assert!(rg.select(NodeId(2)).is_empty());
        assert!(rg.select(NodeId(99)).is_empty());

        // SemanticAction::Focus focuses without selecting; Space checks the focused item.
        let focus_eff = rg.handle_event(&InputEvent::SemanticAction {
            target: NodeId(3),
            action: SemanticAction::Focus,
        });
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(3))));
        assert_eq!(rg.focused(), Some(NodeId(3)));
        assert_eq!(rg.selected(), Some(NodeId(1)));

        // Enter is strictly ignored per WAI-ARIA APG.
        assert!(rg.handle_event(&key_down(Key::Enter)).is_empty());
        assert!(!rg.is_pressed(NodeId(3)));
        assert!(
            rg.handle_event(&InputEvent::KeyUp { key: Key::Enter })
                .is_empty()
        );
        assert_eq!(rg.selected(), Some(NodeId(1)));

        // Space with Ctrl/Alt/Meta is ignored.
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
            assert!(
                rg.handle_event(&InputEvent::KeyDown {
                    key: Key::Space,
                    repeat: false,
                    modifiers,
                })
                .is_empty()
            );
            assert!(!rg.is_pressed(NodeId(3)));
            assert!(
                rg.handle_event(&InputEvent::KeyUp { key: Key::Space })
                    .is_empty()
            );
            assert_eq!(rg.selected(), Some(NodeId(1)));
        }

        // Plain Space presses and checks focused NodeId(3) on KeyUp.
        rg.handle_event(&key_down(Key::Space));
        assert!(rg.is_pressed(NodeId(3)));
        let space_up = rg.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(!rg.is_pressed(NodeId(3)));
        assert!(space_up.contains(&Effect::Activated(NodeId(3))));
        assert_eq!(rg.selected(), Some(NodeId(3)));

        // SemanticAction::Focus / Click on disabled NodeId(2) is ignored and keeps focus.
        assert!(
            rg.handle_event(&InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Focus,
            })
            .is_empty()
        );
        assert!(
            rg.handle_event(&InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Click,
            })
            .is_empty()
        );
        assert_eq!(rg.focused(), Some(NodeId(3)));
        assert_eq!(rg.selected(), Some(NodeId(3)));

        // PointerDown on disabled item in group does NOT clear focus or press.
        rg.handle_event(&key_down(Key::Space));
        assert!(rg.is_pressed(NodeId(3)));
        assert!(
            rg.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            })
            .is_empty()
        );
        assert_eq!(rg.focused(), Some(NodeId(3)));
        assert!(rg.is_pressed(NodeId(3)));

        // Changing focus cancels stale press cleanly.
        assert!(
            rg.set_focused(Some(NodeId(1)))
                .contains(&Effect::SetFocus(NodeId(1)))
        );
        assert!(!rg.is_pressed(NodeId(3)));

        // PointerDown outside clears focus; SemanticAction::Click selects & focuses enabled item.
        let outside = rg.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(outside.contains(&Effect::ClearFocus));
        assert_eq!(rg.focused(), None);

        let click_eff = rg.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(click_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(click_eff.contains(&Effect::Activated(NodeId(1))));
        assert!(click_eff.contains(&Effect::SelectionChanged(vec![NodeId(1)])));
        assert_eq!(rg.focused(), Some(NodeId(1)));
        assert_eq!(rg.selected(), Some(NodeId(1)));
    }
}
