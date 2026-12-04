//! Primitive `AlertDialog`: Hộp thoại cảnh báo bắt buộc phản hồi rõ ràng (vd xóa dữ liệu).
//! Khác với `Dialog` thường:
//! - **KHÔNG đóng** khi click vào lớp nền tối (backdrop).
//! - Mặc định **KHÔNG đóng** bằng `Escape` (có thể bật tùy chọn nếu cần), bắt buộc người dùng
//!   chọn rõ nút `Cancel` hoặc `Confirm`.
//!
//! Spec: W3C WAI-ARIA APG Alert and Message Dialogs Pattern

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, FocusTrap, InputEvent, Key, NodeId,
    PointerButton, PressBehavior, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct AlertDialog {
    dialog_id: NodeId,
    cancel_id: NodeId,
    confirm_id: NodeId,
    allow_escape: bool,
    disclosure: Disclosure,
    trap: FocusTrap,
    recovery: FocusRecovery,
    press: PressBehavior,
}

impl AlertDialog {
    pub fn new(dialog_id: NodeId, cancel_id: NodeId, confirm_id: NodeId) -> Self {
        Self {
            dialog_id,
            cancel_id,
            confirm_id,
            allow_escape: false,
            disclosure: Disclosure::new(dialog_id, false),
            trap: FocusTrap::new(vec![
                FocusItem::enabled(cancel_id),
                FocusItem::enabled(confirm_id),
            ]),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
        }
    }

    pub fn with_allow_escape(mut self, allow: bool) -> Self {
        self.allow_escape = allow;
        self
    }

    pub fn id(&self) -> NodeId {
        self.dialog_id
    }

    pub fn cancel_id(&self) -> NodeId {
        self.cancel_id
    }

    pub fn confirm_id(&self) -> NodeId {
        self.confirm_id
    }

    pub fn allow_escape(&self) -> bool {
        self.allow_escape
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.is_open().then(|| self.trap.focused()).flatten()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.is_open() && self.trap.focused() == Some(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
    }

    pub fn open(&mut self, return_focus_to: Option<NodeId>) -> Vec<Effect> {
        if self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(return_focus_to);
        let mut effects = self.disclosure.open();
        effects.extend(self.trap.activate());
        effects
    }

    pub fn close(&mut self) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        effects.extend(self.trap.deactivate());
        effects.extend(self.disclosure.close());
        effects.extend(self.recovery.restore());
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                // Cố tình KHÔNG đóng và không đánh mất focus khi bấm vào backdrop hay vùng ngoài.
                if let Some(id) = *target
                    && self.trap.contains(id)
                {
                    let mut effects = self.trap.set_focused(Some(id));
                    if !effects.is_empty() {
                        self.press.cancel_into(&mut effects);
                    }
                    self.press
                        .pointer_down_into(*button, Some(id), &mut effects);
                    effects
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, target, .. } if *button == PointerButton::Primary => {
                let valid = target.filter(|id| self.trap.contains(*id));
                let mut effects = self.press.pointer_up(*button, valid);
                self.close_if_action_activated(&mut effects);
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                let chord = modifiers.ctrl || modifiers.alt || modifiers.meta;
                match key {
                    Key::Escape if self.allow_escape && !chord => self.close(),
                    Key::Tab if !chord => {
                        let mut effects = self.press.cancel();
                        effects.extend(self.trap.handle_tab(modifiers.shift));
                        effects
                    }
                    Key::Enter | Key::Space if !chord => {
                        self.press.key_down(key, *repeat, self.trap.focused())
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                self.close_if_action_activated(&mut effects);
                effects
            }
            InputEvent::SemanticAction { target, action } => match action {
                SemanticAction::Click
                    if *target == self.cancel_id || *target == self.confirm_id =>
                {
                    let mut effects = vec![Effect::Activated(*target)];
                    self.close_if_action_activated(&mut effects);
                    effects
                }
                SemanticAction::Focus if self.trap.contains(*target) => {
                    let mut effects = self.trap.set_focused(Some(*target));
                    if !effects.is_empty() {
                        self.press.cancel_into(&mut effects);
                    }
                    effects
                }
                _ => Vec::new(),
            },
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    fn close_if_action_activated(&mut self, effects: &mut Vec<Effect>) {
        let should_close = effects.iter().any(|e| {
            matches!(e, Effect::Activated(id) if *id == self.cancel_id || *id == self.confirm_id)
        });
        if should_close {
            effects.extend(self.close());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn alert_dialog_ignores_backdrop_and_escape_by_default() {
        let mut alert = AlertDialog::new(NodeId(10), NodeId(11), NodeId(12));
        assert_eq!(alert.id(), NodeId(10));
        assert_eq!(alert.cancel_id(), NodeId(11));
        assert_eq!(alert.confirm_id(), NodeId(12));
        assert!(!alert.allow_escape());
        assert_eq!(alert.focused(), None);
        assert!(!alert.is_pressed(NodeId(11)));

        alert.open(Some(NodeId(1)));
        assert!(alert.is_open());
        assert_eq!(alert.focused(), Some(NodeId(11)));

        // Click ngoài / backdrop -> KHÔNG đóng và giữ nguyên focus!
        alert.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(alert.is_open());
        assert!(alert.is_focused(NodeId(11)));

        // Nhấn Esc mặc định -> KHÔNG đóng!
        alert.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(alert.is_open());

        // Bấm Cancel (11) -> đóng & trả focus về NodeId(1).
        alert.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(alert.is_pressed(NodeId(11)));
        let up = alert.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(11)),
        });
        assert!(!alert.is_open());
        assert!(!alert.is_pressed(NodeId(11)));
        assert!(up.contains(&Effect::Activated(NodeId(11))));
        assert!(up.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn focus_trap_keyboard_activation_and_modifier_guards() {
        let mut alert = AlertDialog::new(NodeId(10), NodeId(11), NodeId(12));
        let open = alert.open(Some(NodeId(5)));
        assert!(open.contains(&Effect::SetFocus(NodeId(11))));
        assert_eq!(alert.focused(), Some(NodeId(11)));

        // Tab & Shift+Tab trap strictly between Cancel (11) and Confirm (12), cancelling press.
        alert.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(alert.is_pressed(NodeId(11)));
        let tab = alert.handle_event(&key_down(Key::Tab, Modifiers::default()));
        assert!(tab.contains(&Effect::SetFocus(NodeId(12))));
        assert!(!alert.is_pressed(NodeId(11)));
        assert_eq!(alert.focused(), Some(NodeId(12)));

        alert.handle_event(&key_down(Key::Tab, Modifiers::default()));
        assert_eq!(alert.focused(), Some(NodeId(11)));

        alert.handle_event(&key_down(
            Key::Tab,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        ));
        assert_eq!(alert.focused(), Some(NodeId(12)));

        // Modifier chords on Enter / Space / Tab are ignored.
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
                assert!(alert.handle_event(&key_down(key, modifiers)).is_empty());
                assert!(!alert.is_pressed(NodeId(12)));
                assert_eq!(alert.focused(), Some(NodeId(12)));
                assert!(alert.is_open());
            }
        }

        // Plain Enter activates Confirm (12) on KeyUp, closes, and restores focus to trigger.
        alert.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert!(alert.is_pressed(NodeId(12)));
        let up = alert.handle_event(&InputEvent::KeyUp { key: Key::Enter });
        assert!(up.contains(&Effect::Activated(NodeId(12))));
        assert!(up.contains(&Effect::SetFocus(NodeId(5))));
        assert!(!alert.is_open());
        assert_eq!(alert.focused(), None);
        assert!(!alert.is_pressed(NodeId(12)));
    }

    #[test]
    fn semantic_actions_window_blur_and_optional_escape_behave_per_apg() {
        let mut alert =
            AlertDialog::new(NodeId(20), NodeId(21), NodeId(22)).with_allow_escape(true);
        assert!(alert.allow_escape());
        alert.open(Some(NodeId(7)));

        // SemanticAction::Focus moves trap focus and cancels active press.
        alert.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(alert.is_pressed(NodeId(21)));
        let focus_confirm = alert.handle_event(&InputEvent::SemanticAction {
            target: NodeId(22),
            action: SemanticAction::Focus,
        });
        assert!(focus_confirm.contains(&Effect::SetFocus(NodeId(22))));
        assert!(!alert.is_pressed(NodeId(21)));
        assert_eq!(alert.focused(), Some(NodeId(22)));

        // WindowFocused(false) cancels in-progress press without closing.
        alert.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(22)),
        });
        assert!(alert.is_pressed(NodeId(22)));
        let blur = alert.handle_event(&InputEvent::WindowFocused(false));
        assert!(blur.contains(&Effect::RequestRedraw));
        assert!(!alert.is_pressed(NodeId(22)));
        assert!(alert.is_open());

        // PointerUp after blur does not activate.
        let up_after_blur = alert.handle_event(&InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(22)),
        });
        assert!(up_after_blur.is_empty());
        assert!(alert.is_open());

        // SemanticAction::Click on Cancel or Confirm emits Activated, closes, and restores focus.
        let click_cancel = alert.handle_event(&InputEvent::SemanticAction {
            target: NodeId(21),
            action: SemanticAction::Click,
        });
        assert!(click_cancel.contains(&Effect::Activated(NodeId(21))));
        assert!(click_cancel.contains(&Effect::SetFocus(NodeId(7))));
        assert!(!alert.is_open());

        alert.open(Some(NodeId(7)));
        let click_confirm = alert.handle_event(&InputEvent::SemanticAction {
            target: NodeId(22),
            action: SemanticAction::Click,
        });
        assert!(click_confirm.contains(&Effect::Activated(NodeId(22))));
        assert!(click_confirm.contains(&Effect::SetFocus(NodeId(7))));
        assert!(!alert.is_open());

        // With allow_escape(true), chorded Escape is ignored while plain Escape closes & restores focus.
        alert.open(Some(NodeId(7)));
        assert!(
            alert
                .handle_event(&key_down(
                    Key::Escape,
                    Modifiers {
                        ctrl: true,
                        ..Default::default()
                    },
                ))
                .is_empty()
        );
        assert!(alert.is_open());
        let esc = alert.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!alert.is_open());
        assert!(esc.contains(&Effect::SetFocus(NodeId(7))));
    }

    #[test]
    fn semantics_node_labelled_passes_wai_aria_audit() {
        let mut alert = AlertDialog::new(NodeId(100), NodeId(103), NodeId(104));
        assert!(
            alert
                .semantics_node_labelled(
                    NodeId(101),
                    NodeId(102),
                    Rect::default(),
                    [NodeId(101), NodeId(102), NodeId(103), NodeId(104)],
                )
                .is_none()
        );

        alert.open(Some(NodeId(1)));
        let dialog_node = alert
            .semantics_node_labelled(
                NodeId(101),
                NodeId(102),
                Rect {
                    x: 10.0,
                    y: 20.0,
                    width: 400.0,
                    height: 160.0,
                },
                [NodeId(101), NodeId(102), NodeId(103), NodeId(104)],
            )
            .unwrap();
        assert_eq!(dialog_node.role, Role::AlertDialog);
        assert!(dialog_node.modal);
        assert_eq!(dialog_node.labelled_by, [NodeId(101)]);
        assert_eq!(dialog_node.described_by, [NodeId(102)]);
        assert_eq!(
            dialog_node.children,
            [NodeId(101), NodeId(102), NodeId(103), NodeId(104)]
        );

        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(103)));
        tree.push(SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([NodeId(100)]));
        tree.push(dialog_node);
        tree.push(SemanticsNode::new(NodeId(101), Role::Heading, "Delete project?").with_level(2));
        tree.push(SemanticsNode::new(
            NodeId(102),
            Role::Label,
            "This action cannot be undone.",
        ));
        tree.push(SemanticsNode::new(NodeId(103), Role::Button, "Cancel"));
        tree.push(SemanticsNode::new(NodeId(104), Role::Button, "Delete"));
        assert!(
            audit_semantics_tree(&tree).is_empty(),
            "AlertDialog ARIA violations: {:?}",
            audit_semantics_tree(&tree)
        );
    }
}
