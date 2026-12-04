//! Primitive `Resizable`: Chia 2 panel kéo giãn bằng thanh ngăn (Splitter) bọc `ResizableBehavior`.
//!
//! Spec: W3C WAI-ARIA APG Window Splitter Pattern

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, Orientation, PointerButton, ResizableBehavior, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct Resizable {
    pub(crate) handle_id: NodeId,
    pub(crate) behavior: ResizableBehavior,
    controls: Option<NodeId>,
    focused: bool,
    disabled: bool,
}

impl Resizable {
    pub fn new(
        handle_id: NodeId,
        orientation: Orientation,
        min_size: f64,
        max_size: f64,
        initial_size: f64,
        step: f64,
    ) -> Self {
        Self {
            handle_id,
            behavior: ResizableBehavior::new(
                handle_id,
                orientation,
                min_size,
                max_size,
                initial_size,
                step,
            ),
            controls: None,
            focused: false,
            disabled: false,
        }
    }

    /// Track the size of the bottom or right pane of the split.
    pub fn with_primary_at_end(mut self) -> Self {
        self.behavior = self.behavior.with_primary_at_end();
        self
    }

    pub fn with_collapsible(mut self, collapsible: bool) -> Self {
        self.behavior = self.behavior.with_collapsible(collapsible);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            let _ = self.set_disabled(true);
        } else {
            self.disabled = false;
        }
        self
    }

    pub fn with_controls(mut self, primary_pane_id: NodeId) -> Self {
        self.controls = Some(primary_pane_id);
        self
    }

    pub fn controls(&self) -> Option<NodeId> {
        self.controls
    }

    pub const fn handle_id(&self) -> NodeId {
        self.handle_id
    }

    pub fn orientation(&self) -> Orientation {
        self.behavior.orientation()
    }

    /// W3C WAI-ARIA 1.2 divider orientation (orthogonal to the split axis).
    pub fn separator_orientation(&self) -> Orientation {
        match self.behavior.orientation() {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        }
    }

    pub fn min_size(&self) -> f64 {
        self.behavior.min_size()
    }

    pub fn max_size(&self) -> f64 {
        self.behavior.max_size()
    }

    /// Apply the viewport's limit for the primary pane during layout.
    pub fn set_available_size(&mut self, available_size: f64) {
        self.behavior.set_available_size(available_size);
    }

    pub fn step(&self) -> f64 {
        self.behavior.step()
    }

    pub fn is_collapsible(&self) -> bool {
        self.behavior.is_collapsible()
    }

    pub fn is_primary_at_end(&self) -> bool {
        self.behavior.is_primary_at_end()
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = self.set_focused(false);
            let cancel_eff = self.behavior.cancel();
            for effect in cancel_eff {
                if !eff.contains(&effect) {
                    eff.push(effect);
                }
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

    pub fn primary_size(&self) -> f64 {
        self.behavior.size()
    }

    pub fn is_collapsed(&self) -> bool {
        self.behavior.is_collapsed()
    }

    pub fn is_dragging(&self) -> bool {
        self.behavior.is_dragging()
    }

    /// `true` khi đã nhấn xuống nhưng chưa vượt ngưỡng kéo.
    pub fn is_pending(&self) -> bool {
        self.behavior.is_pending()
    }

    /// Ngưỡng bắt đầu kéo (px); `0.0` để handle bám con trỏ ngay lập tức.
    pub fn with_drag_threshold(mut self, px: f64) -> Self {
        self.behavior = self.behavior.with_drag_threshold(px);
        self
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if focused && self.disabled {
            return Vec::new();
        }
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.handle_id), Effect::RequestRedraw]
        } else {
            let mut effects = self.behavior.cancel();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    /// Synchronize `focused` from the host's focus state without emitting `Effect::SetFocus`.
    pub fn sync_focus(&mut self, focused: bool) {
        self.focused = focused && !self.disabled;
    }

    pub fn set_size(&mut self, size: f64) -> Vec<Effect> {
        self.behavior.set_size_clamped(size)
    }

    pub fn toggle_collapse(&mut self) -> Vec<Effect> {
        self.behavior.toggle_collapse()
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if let InputEvent::WindowFocused(false) = event {
            return self.behavior.cancel();
        }
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.handle_id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.behavior.pointer_down(*button, *position));
                    effects
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::PointerMoved { position, .. } => self.behavior.pointer_move(*position),
            InputEvent::PointerUp {
                button, position, ..
            } => self.behavior.pointer_up_at(*button, *position),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if self.focused || (matches!(key, Key::Escape) && self.is_dragging()) => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                if matches!(key, Key::Escape) && self.is_dragging() {
                    return self.behavior.cancel_and_restore();
                }
                if !self.focused || (matches!(key, Key::Enter) && *repeat) {
                    return Vec::new();
                }
                self.behavior.handle_key_down(key, modifiers.shift)
            }
            InputEvent::SemanticAction { target, action } if *target == self.handle_id => {
                match action {
                    SemanticAction::Focus => self.set_focused(true),
                    SemanticAction::Click => self.toggle_collapse(),
                    SemanticAction::Increment => self.set_size(self.primary_size() + self.step()),
                    SemanticAction::Decrement => self.set_size(self.primary_size() - self.step()),
                    SemanticAction::SetValue(v) => self.set_size(*v),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Key, Modifiers, Point, Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree,
    };

    #[test]
    fn resizable_handles_drag_and_keyboard_collapse() {
        let mut r = Resizable::new(
            NodeId(1),
            Orientation::Horizontal,
            150.0,
            450.0,
            220.0,
            10.0,
        );

        r.handle_event(&InputEvent::PointerDown {
            position: Point { x: 220.0, y: 100.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(r.is_dragging());
        assert!(r.is_focused());

        r.handle_event(&InputEvent::PointerMoved {
            position: Point { x: 300.0, y: 100.0 },
            target: Some(NodeId(1)),
        });
        assert_eq!(r.primary_size(), 300.0);

        r.handle_event(&InputEvent::PointerUp {
            position: Point { x: 300.0, y: 100.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(!r.is_dragging());

        r.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(r.is_collapsed());
    }

    #[test]
    fn escape_restores_drag_start_size_and_home_end_uncollapse_at_bounds() {
        let mut r = Resizable::new(
            NodeId(1),
            Orientation::Horizontal,
            120.0,
            360.0,
            220.0,
            15.0,
        );

        r.handle_event(&InputEvent::PointerDown {
            position: Point { x: 220.0, y: 40.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        r.handle_event(&InputEvent::PointerMoved {
            position: Point { x: 310.0, y: 40.0 },
            target: Some(NodeId(1)),
        });
        assert_eq!(r.primary_size(), 310.0);

        let esc = r.handle_event(&InputEvent::KeyDown {
            key: Key::Escape,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!r.is_dragging());
        assert_eq!(r.primary_size(), 220.0);
        assert!(esc.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(esc.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 220.0,
        }));

        // Collapse at min_size and press Home -> uncollapses AND emits ValueChanged(120.0).
        r.handle_event(&InputEvent::KeyDown {
            key: Key::Home,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(r.primary_size(), 120.0);
        r.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(r.is_collapsed());

        let home = r.handle_event(&InputEvent::KeyDown {
            key: Key::Home,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!r.is_collapsed());
        assert_eq!(r.primary_size(), 120.0);
        assert!(home.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 120.0,
        }));

        // Collapse at max_size and press End -> uncollapses AND emits ValueChanged(360.0).
        r.handle_event(&InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert_eq!(r.primary_size(), 360.0);
        r.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(r.is_collapsed());

        let end = r.handle_event(&InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!r.is_collapsed());
        assert_eq!(r.primary_size(), 360.0);
        assert!(end.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 360.0,
        }));
    }

    #[test]
    fn guards_enter_repeat_modifiers_and_disabled_state() {
        let mut r = Resizable::new(
            NodeId(2),
            Orientation::Horizontal,
            120.0,
            360.0,
            220.0,
            15.0,
        );
        r.sync_focus(true);
        assert!(r.is_focused());

        // Enter repeat is ignored so holding Enter does not flicker collapse/restore.
        assert!(
            r.handle_event(&InputEvent::KeyDown {
                key: Key::Enter,
                repeat: true,
                modifiers: Modifiers::default(),
            })
            .is_empty()
        );
        assert!(!r.is_collapsed());

        // Stray ctrl / alt / meta modifiers are ignored.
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
                r.handle_event(&InputEvent::KeyDown {
                    key: Key::ArrowRight,
                    repeat: false,
                    modifiers,
                })
                .is_empty()
            );
            assert_eq!(r.primary_size(), 220.0);
        }

        // Start a drag then disable -> cancels drag and clears focus; subsequent input is ignored.
        r.handle_event(&InputEvent::PointerDown {
            position: Point { x: 220.0, y: 10.0 },
            button: PointerButton::Primary,
            target: Some(NodeId(2)),
        });
        assert!(r.is_dragging());
        let dis = r.set_disabled(true);
        assert!(r.is_disabled());
        assert!(!r.is_dragging());
        assert!(!r.is_focused());
        assert!(dis.contains(&Effect::ReleasePointer(NodeId(2))));
        assert!(dis.contains(&Effect::ClearFocus));

        assert!(
            r.handle_event(&InputEvent::PointerDown {
                position: Point { x: 220.0, y: 10.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            })
            .is_empty()
        );
        assert!(
            r.handle_event(&InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Increment,
            })
            .is_empty()
        );
        assert_eq!(r.primary_size(), 220.0);

        let r2 = Resizable::new(NodeId(3), Orientation::Vertical, 100.0, 300.0, 150.0, 10.0)
            .with_disabled(true);
        assert!(r2.is_disabled());
        assert!(!r2.is_focused());
    }

    #[test]
    fn semantic_actions_orientation_controls_and_aria_audit_work() {
        let mut r = Resizable::new(
            NodeId(10),
            Orientation::Horizontal,
            120.0,
            360.0,
            220.0,
            15.0,
        )
        .with_controls(NodeId(11))
        .with_collapsible(true);

        assert_eq!(r.handle_id(), NodeId(10));
        assert_eq!(r.orientation(), Orientation::Horizontal);
        assert_eq!(r.separator_orientation(), Orientation::Vertical);
        assert_eq!(r.controls(), Some(NodeId(11)));
        assert_eq!(r.min_size(), 120.0);
        assert_eq!(r.max_size(), 360.0);
        assert_eq!(r.step(), 15.0);
        assert!(r.is_collapsible());

        let v = Resizable::new(NodeId(20), Orientation::Vertical, 100.0, 300.0, 150.0, 10.0);
        assert_eq!(v.separator_orientation(), Orientation::Horizontal);

        // SemanticAction::{Focus, Increment, Decrement, SetValue, Click}.
        let focus_eff = r.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::Focus,
        });
        assert!(r.is_focused());
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(10))));

        r.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::Increment,
        });
        assert_eq!(r.primary_size(), 235.0);

        r.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::Decrement,
        });
        assert_eq!(r.primary_size(), 220.0);

        r.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::SetValue(300.0),
        });
        assert_eq!(r.primary_size(), 300.0);

        let audit_state = |res: &Resizable, focused: bool| {
            let mut tree = SemanticsTree::new(NodeId(1)).with_focus(focused.then_some(NodeId(10)));
            tree.push(
                SemanticsNode::new(NodeId(1), Role::Window, "Workspace")
                    .with_children([NodeId(11), NodeId(10)]),
            );
            tree.push(SemanticsNode::new(NodeId(11), Role::Region, "Inspector"));
            tree.push(res.semantics_node(
                "Resize inspector",
                Rect {
                    x: 300.0,
                    y: 0.0,
                    width: 6.0,
                    height: 400.0,
                },
            ));
            assert!(
                audit_semantics_tree(&tree).is_empty(),
                "audit failed: {:?}",
                audit_semantics_tree(&tree)
            );
            tree
        };

        let expanded_tree = audit_state(&r, true);
        let sem_exp = expanded_tree.find(NodeId(10)).unwrap();
        assert_eq!(sem_exp.role, Role::Splitter);
        assert_eq!(sem_exp.orientation, Some(Orientation::Vertical));
        assert_eq!(sem_exp.controls, [NodeId(11)]);
        assert_eq!(sem_exp.value, Some(300.0));
        assert_eq!(sem_exp.range.unwrap().min, 0.0);
        assert_eq!(sem_exp.range.unwrap().max, 360.0);
        assert_eq!(sem_exp.range.unwrap().step, 15.0);
        assert_eq!(sem_exp.value_text.as_deref(), Some("300 px"));

        r.handle_event(&InputEvent::SemanticAction {
            target: NodeId(10),
            action: SemanticAction::Click,
        });
        assert!(r.is_collapsed());
        assert_eq!(r.primary_size(), 0.0);

        let collapsed_tree = audit_state(&r, true);
        let sem_col = collapsed_tree.find(NodeId(10)).unwrap();
        assert_eq!(sem_col.value, Some(0.0));
        assert_eq!(sem_col.value_text.as_deref(), Some("Collapsed"));

        let explicit = r.semantics_node_controlling("Resize", Rect::default(), NodeId(99));
        assert_eq!(explicit.controls, [NodeId(99)]);

        // Non-collapsible reports min_size as range.min.
        let fixed = r.clone().with_collapsible(false);
        assert!(!fixed.is_collapsed());
        assert_eq!(
            fixed
                .semantics_node("Resize", Rect::default())
                .range
                .unwrap()
                .min,
            120.0
        );
    }
}
