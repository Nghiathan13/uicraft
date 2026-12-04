//! Primitive `Popover`: Khung nội dung nổi (non-modal) gắn vào nút trigger.
//! Ghép `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! Đóng khi nhấn `Esc` (trả focus về trigger) hoặc click ra ngoài vùng trigger & content.
//!
//! Spec: W3C Open UI Popover + Radix `Popover`

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, SemanticAction, Size, compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct Popover {
    pub(crate) trigger_id: NodeId,
    pub(crate) content_id: NodeId,
    pub(crate) inner_ids: Vec<NodeId>,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    press: PressBehavior,
    trigger_focused: bool,
    disabled: bool,
    popup_options: PopupOptions,
}

impl Popover {
    pub fn new(
        trigger_id: NodeId,
        content_id: NodeId,
        inner_ids: impl IntoIterator<Item = NodeId>,
    ) -> Self {
        Self {
            trigger_id,
            content_id,
            inner_ids: inner_ids.into_iter().collect(),
            disclosure: Disclosure::new(content_id, false),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
            trigger_focused: false,
            disabled: false,
            popup_options: PopupOptions::default(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        let _ = self.set_disabled(disabled);
        self
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn content_id(&self) -> NodeId {
        self.content_id
    }

    pub fn inner_ids(&self) -> &[NodeId] {
        &self.inner_ids
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_trigger_focused(&self) -> bool {
        self.trigger_focused
    }

    pub fn is_trigger_pressed(&self) -> bool {
        self.press.is_pressed(self.trigger_id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.trigger_id || id == self.content_id || self.inner_ids.contains(&id)
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = self.close(false);
            if self.trigger_focused {
                eff.extend(self.set_trigger_focused(false));
            } else {
                eff.extend(self.press.cancel());
            }
            eff
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.trigger_focused == focused {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else {
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, popup_size, viewport, self.popup_options)
    }

    fn is_inside_content(&self, id: NodeId) -> bool {
        id == self.content_id || self.inner_ids.contains(&id)
    }

    pub fn open(&mut self) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.open());
        effects
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.close());
        if restore_focus {
            self.trigger_focused = true;
            effects.extend(self.recovery.restore());
        } else {
            self.trigger_focused = false;
            self.recovery.clear();
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return match event {
                InputEvent::WindowFocused(false) => self.press.cancel(),
                _ => Vec::new(),
            };
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    if self.is_open() {
                        self.close(true)
                    } else {
                        self.open()
                    }
                } else if self.is_open() {
                    let inside = target.is_some_and(|id| self.is_inside_content(id));
                    if inside {
                        Vec::new()
                    } else {
                        self.close(false)
                    }
                } else if self.trigger_focused {
                    self.set_trigger_focused(false)
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                let chord = modifiers.ctrl || modifiers.alt || modifiers.meta;
                match key {
                    Key::Escape if !chord && self.is_open() => self.close(true),
                    Key::Tab if !chord && !self.is_open() && !self.trigger_focused => {
                        self.set_trigger_focused(true)
                    }
                    Key::Enter | Key::Space if !chord && self.trigger_focused => {
                        self.press.key_down(key, *repeat, Some(self.trigger_id))
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    if self.is_open() {
                        effects.extend(self.close(true));
                    } else {
                        effects.extend(self.open());
                    }
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if *target == self.trigger_id => {
                match action {
                    SemanticAction::Focus => self.set_trigger_focused(true),
                    SemanticAction::Click => {
                        if self.is_open() {
                            self.close(true)
                        } else {
                            self.open()
                        }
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
    use uicraft_behaviors::{
        Modifiers, Point, PopupAlign, PopupSide, Role, SemanticsNode, SemanticsTree,
        audit_semantics_tree,
    };

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn popover_keeps_open_on_inside_click_and_closes_on_outside_or_escape() {
        let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]);

        // Click trigger -> mở.
        pop.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(pop.is_open());

        // Click phần tử con (NodeId(3)) bên trong -> vẫn giữ mở.
        pop.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(3)),
        });
        assert!(pop.is_open());

        // Esc -> đóng và trả focus về trigger.
        let effects = pop.handle_event(&InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!pop.is_open());
        assert!(effects.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn popover_keyboard_enter_space_toggle_and_modifier_chord_guard() {
        let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3), NodeId(4)]);
        assert_eq!(pop.trigger_id(), NodeId(1));
        assert_eq!(pop.content_id(), NodeId(2));
        assert_eq!(pop.inner_ids(), [NodeId(3), NodeId(4)]);
        assert!(pop.contains(NodeId(1)));
        assert!(pop.contains(NodeId(2)));
        assert!(pop.contains(NodeId(3)));
        assert!(!pop.contains(NodeId(99)));

        // Focus trigger via set_trigger_focused.
        let focus_eff = pop.set_trigger_focused(true);
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(focus_eff.contains(&Effect::RequestRedraw));
        assert!(pop.is_trigger_focused());
        assert!(pop.set_trigger_focused(true).is_empty());

        // Modifier chords on Enter, Space, Tab, and Escape are ignored.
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
            for key in [Key::Enter, Key::Space, Key::Tab] {
                assert!(
                    pop.handle_event(&key_down(key.clone(), modifiers))
                        .is_empty()
                );
                assert!(!pop.is_trigger_pressed());
                assert!(!pop.is_open());
            }
        }

        // Space toggles closed -> open on KeyUp, tracking pressed state during KeyDown.
        let down = pop.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert_eq!(down, vec![Effect::RequestRedraw]);
        assert!(pop.is_trigger_pressed());
        assert!(!pop.is_open());
        let up = pop.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(!pop.is_trigger_pressed());
        assert!(pop.is_open());
        assert!(up.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));

        // Ctrl+Escape does NOT close open popover.
        assert!(
            pop.handle_event(&key_down(
                Key::Escape,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                }
            ))
            .is_empty()
        );
        assert!(pop.is_open());

        // Returning focus to trigger and pressing Enter toggles open -> closed with restore_focus.
        let _ = pop.set_trigger_focused(true);
        pop.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert!(pop.is_trigger_pressed());
        let close_eff = pop.handle_event(&InputEvent::KeyUp { key: Key::Enter });
        assert!(!pop.is_open());
        assert!(!pop.is_trigger_pressed());
        assert!(pop.is_trigger_focused());
        assert!(close_eff.contains(&Effect::SetFocus(NodeId(1))));

        // WindowFocused(false) cancels in-progress press.
        pop.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(pop.is_trigger_pressed());
        pop.handle_event(&InputEvent::WindowFocused(false));
        assert!(!pop.is_trigger_pressed());
    }

    #[test]
    fn popover_outside_click_does_not_restore_focus_and_inside_content_stays_open() {
        let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]);
        pop.open();
        assert!(pop.is_open());

        // Clicking panel surface itself keeps popover open.
        assert!(
            pop.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            })
            .is_empty()
        );
        assert!(pop.is_open());

        // Clicking outside closes without SetFocus(trigger_id).
        let outside = pop.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(99)),
        });
        assert!(!pop.is_open());
        assert!(!pop.is_trigger_focused());
        assert!(!outside.contains(&Effect::SetFocus(NodeId(1))));
        assert!(outside.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false
        }));
    }

    #[test]
    fn popover_disabled_blocks_opening_focusing_and_closes_when_disabled() {
        let mut disabled_pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]).with_disabled(true);
        assert!(disabled_pop.is_disabled());
        assert!(disabled_pop.open().is_empty());
        assert!(!disabled_pop.is_open());
        assert!(disabled_pop.set_trigger_focused(true).is_empty());
        assert!(!disabled_pop.is_trigger_focused());
        assert!(
            disabled_pop
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(NodeId(1)),
                })
                .is_empty()
        );
        assert!(
            disabled_pop
                .handle_event(&InputEvent::SemanticAction {
                    target: NodeId(1),
                    action: SemanticAction::Click,
                })
                .is_empty()
        );
        assert!(!disabled_pop.is_open());

        // Disabling an open popover closes it without stealing focus; disabling focused trigger blurs.
        let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]);
        pop.open();
        assert!(pop.is_open());
        let dis_eff = pop.set_disabled(true);
        assert!(pop.is_disabled());
        assert!(!pop.is_open());
        assert!(!dis_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(dis_eff.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false
        }));

        let _ = pop.set_disabled(false);
        assert!(!pop.is_disabled());
        let _ = pop.set_trigger_focused(true);
        pop.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(pop.is_trigger_pressed());
        let blur_eff = pop.set_disabled(true);
        assert!(!pop.is_trigger_focused());
        assert!(!pop.is_trigger_pressed());
        assert!(blur_eff.contains(&Effect::ClearFocus));
    }

    #[test]
    fn popover_semantic_actions_and_popup_options_work() {
        let mut pop = Popover::new(NodeId(1), NodeId(2), [NodeId(3)]).with_popup_options(
            PopupOptions::default()
                .with_side(PopupSide::Top)
                .with_align(PopupAlign::End),
        );
        let pos = pop.compute_popup_rect(
            Rect {
                x: 200.0,
                y: 300.0,
                width: 100.0,
                height: 32.0,
            },
            Size {
                width: 240.0,
                height: 120.0,
            },
            Size {
                width: 800.0,
                height: 600.0,
            },
        );
        assert_eq!(pos.side, PopupSide::Top);
        assert_eq!(pos.rect.x, 60.0);

        let f_eff = pop.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Focus,
        });
        assert!(f_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(pop.is_trigger_focused());

        // SemanticAction::Click toggles open and close(true).
        let click_open = pop.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(pop.is_open());
        assert!(click_open.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true
        }));
        let click_close = pop.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(!pop.is_open());
        assert!(click_close.contains(&Effect::SetFocus(NodeId(1))));
        assert!(click_close.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false
        }));
    }

    #[test]
    fn popover_labelled_semantics_pass_aria_audit_non_modal() {
        let trigger_id = NodeId(10);
        let content_id = NodeId(11);
        let title_id = NodeId(12);
        let desc_id = NodeId(13);
        let action_id = NodeId(14);
        let close_id = NodeId(15);

        let mut pop = Popover::new(trigger_id, content_id, [action_id, close_id]);
        let r = Rect {
            x: 20.0,
            y: 20.0,
            width: 160.0,
            height: 32.0,
        };

        // Closed state: trigger has expanded=false, no controls, content returns None.
        let closed_trig = pop.trigger_semantics_node("Notification settings", r);
        assert_eq!(closed_trig.role, Role::Button);
        assert_eq!(closed_trig.expanded, Some(false));
        assert!(!closed_trig.disabled);
        assert!(closed_trig.controls.is_empty());
        assert!(
            pop.content_semantics_node_labelled(
                title_id,
                desc_id,
                r,
                [title_id, desc_id, action_id, close_id]
            )
            .is_none()
        );

        let mut closed_tree = SemanticsTree::new(NodeId(1));
        closed_tree
            .push(SemanticsNode::new(NodeId(1), Role::Window, "Root").with_children([trigger_id]));
        closed_tree.push(closed_trig);
        assert!(audit_semantics_tree(&closed_tree).is_empty());

        // Open state: trigger has expanded=true & controls=[content_id]; content is non-modal Dialog.
        pop.open();
        let open_trig = pop.trigger_semantics_node("Notification settings", r);
        assert_eq!(open_trig.expanded, Some(true));
        assert_eq!(open_trig.controls, [content_id]);
        let content = pop
            .content_semantics_node_labelled(
                title_id,
                desc_id,
                r,
                [title_id, desc_id, action_id, close_id],
            )
            .unwrap();
        assert_eq!(content.role, Role::Dialog);
        assert!(!content.modal);
        assert_eq!(content.labelled_by, [title_id]);
        assert_eq!(content.described_by, [desc_id]);
        assert_eq!(content.children, [title_id, desc_id, action_id, close_id]);

        let mut open_tree = SemanticsTree::new(NodeId(1));
        open_tree.push(
            SemanticsNode::new(NodeId(1), Role::Window, "Root")
                .with_children([trigger_id, content_id]),
        );
        open_tree.push(open_trig);
        open_tree.push(content);
        open_tree.push(
            SemanticsNode::new(title_id, Role::Heading, "Notification settings").with_level(2),
        );
        open_tree.push(SemanticsNode::new(desc_id, Role::Label, "Pause alerts."));
        open_tree.push(SemanticsNode::new(action_id, Role::Button, "Pause alerts"));
        open_tree.push(SemanticsNode::new(close_id, Role::Button, "Done"));
        let violations = audit_semantics_tree(&open_tree);
        assert!(
            violations.is_empty(),
            "Popover ARIA violations: {violations:?}"
        );
    }
}
