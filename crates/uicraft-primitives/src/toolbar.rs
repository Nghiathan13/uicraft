//! Primitive `Toolbar`: Ghép `RovingFocus` + `PressBehavior` từ Tầng 2 (`uicraft-behaviors`).
//!
//! Spec: W3C WAI-ARIA APG Toolbar Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SemanticAction,
};

#[derive(Debug, Clone)]
pub struct Toolbar {
    items: Vec<FocusItem>,
    focus: RovingFocus,
    last_focused: Option<NodeId>,
    press: PressBehavior,
}

impl Toolbar {
    pub fn horizontal(item_ids: impl IntoIterator<Item = NodeId>) -> Self {
        Self::new(item_ids.into_iter().map(FocusItem::enabled))
    }

    /// Create a horizontal toolbar with individually enabled or disabled controls.
    pub fn new(items: impl IntoIterator<Item = FocusItem>) -> Self {
        let items: Vec<_> = items.into_iter().collect();
        Self {
            focus: RovingFocus::new(
                items.clone(),
                RovingFocusOptions {
                    orientation: Orientation::Horizontal,
                    loop_navigation: true,
                },
            ),
            items,
            last_focused: None,
            press: PressBehavior::new(),
        }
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

    /// The single sequential entry point, including when focus is elsewhere.
    pub fn tab_stop(&self) -> Option<NodeId> {
        self.last_focused.or_else(|| {
            self.items
                .iter()
                .find(|item| !item.disabled)
                .map(|item| item.id)
        })
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.focus.focused()
    }

    pub fn is_focused(&self, id: NodeId) -> bool {
        self.focus.focused() == Some(id)
    }

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target.filter(|id| self.contains(*id) && !self.is_disabled(*id));
        if self.focused() == target {
            return Vec::new();
        }
        let mut effects = self.press.cancel();
        self.focus.set_focused_into(target, &mut effects);
        if target.is_some() {
            self.last_focused = target;
        }
        effects
    }

    /// Let the host handle sequential focus traversal with [Self::tab_stop].
    /// A directly forwarded Tab can enter the toolbar without moving between its buttons.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                match target {
                    Some(id) if self.contains(*id) && !self.is_disabled(*id) => {
                        let mut effects = self.set_focused(Some(*id));
                        self.press
                            .pointer_down_into(*button, Some(*id), &mut effects);
                        effects
                    }
                    Some(id) if self.contains(*id) => Vec::new(),
                    _ => self.set_focused(None),
                }
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.meta => match key {
                Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    self.focus.handle_key_down_into(key, &mut effects);
                    if let Some(id) = self.focused() {
                        self.last_focused = Some(id);
                    }
                    effects
                }
                Key::Tab if self.focused().is_none() => self.set_focused(self.tab_stop()),
                Key::Escape => self.press.cancel(),
                Key::Space | Key::Enter => self.press.key_down(key, *repeat, self.focus.focused()),
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key } => self.press.key_up(key),
            InputEvent::WindowFocused(false) => self.press.cancel(),
            InputEvent::SemanticAction { target, action }
                if self.contains(*target) && !self.is_disabled(*target) =>
            {
                match action {
                    SemanticAction::Focus => self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut effects = self.press.cancel();
                        effects.push(Effect::Activated(*target));
                        effects
                    }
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

    #[test]
    fn toolbar_combines_roving_focus_and_press() {
        let mut toolbar = Toolbar::horizontal([NodeId(1), NodeId(2), NodeId(3)]);

        // Nhấn ArrowRight -> focus NodeId(1)
        toolbar.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert!(toolbar.is_focused(NodeId(1)));

        // Nhấn Space xuống rồi nhả ra -> kích hoạt NodeId(1)
        toolbar.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert!(toolbar.is_pressed(NodeId(1)));

        let effects = toolbar.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(effects.contains(&Effect::Activated(NodeId(1))));
        assert!(!toolbar.is_pressed(NodeId(1)));
    }

    #[test]
    fn toolbar_remembers_one_tab_stop_and_ignores_unowned_activation() {
        use uicraft_behaviors::Modifiers;

        let [disabled, first, last, outsider] = [NodeId(1), NodeId(2), NodeId(3), NodeId(4)];
        let mut toolbar = Toolbar::new([
            FocusItem::disabled(disabled),
            FocusItem::enabled(first),
            FocusItem::enabled(last),
        ]);
        assert_eq!(toolbar.tab_stop(), Some(first));
        assert!(
            toolbar
                .button_semantics(disabled, "Disabled", Default::default())
                .disabled
        );
        let semantic = |target, action| InputEvent::SemanticAction { target, action };
        let down = |id| InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(id),
        };
        let up = |id| InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(id),
        };
        for id in [outsider, disabled] {
            assert!(toolbar.handle_event(&down(id)).is_empty());
            assert!(toolbar.handle_event(&up(id)).is_empty());
            assert!(
                toolbar
                    .handle_event(&semantic(id, SemanticAction::Focus))
                    .is_empty()
            );
            assert!(
                toolbar
                    .handle_event(&semantic(id, SemanticAction::Click))
                    .is_empty()
            );
        }
        assert!(toolbar.focused().is_none());
        let keydown = |key, modifiers| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        };
        assert!(
            toolbar
                .handle_event(&keydown(Key::Tab, Modifiers::default()))
                .contains(&Effect::SetFocus(first))
        );
        assert!(
            toolbar
                .handle_event(&keydown(Key::Tab, Modifiers::default()))
                .is_empty()
        );
        assert!(
            toolbar
                .handle_event(&keydown(
                    Key::ArrowRight,
                    Modifiers {
                        ctrl: true,
                        ..Modifiers::default()
                    }
                ))
                .is_empty()
        );
        toolbar.handle_event(&keydown(Key::ArrowLeft, Modifiers::default()));
        assert_eq!(toolbar.focused(), Some(last));
        toolbar.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: true,
            modifiers: Modifiers::default(),
        });
        assert_eq!(toolbar.focused(), Some(first));
        toolbar.handle_event(&keydown(Key::End, Modifiers::default()));
        assert_eq!(toolbar.focused(), Some(last));
        assert!(
            toolbar
                .handle_event(&InputEvent::KeyDown {
                    key: Key::Space,
                    repeat: true,
                    modifiers: Modifiers::default(),
                })
                .is_empty()
        );
        assert!(toolbar.pressed().is_none());
        toolbar.handle_event(&keydown(Key::Space, Modifiers::default()));
        assert_eq!(toolbar.pressed(), Some(last));
        toolbar.set_focused(None);
        assert!(
            toolbar
                .handle_event(&InputEvent::KeyUp { key: Key::Space })
                .is_empty()
        );
        assert!(toolbar.focused().is_none());
        assert_eq!(toolbar.tab_stop(), Some(last));
        toolbar.handle_event(&keydown(
            Key::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        ));
        assert_eq!(toolbar.focused(), Some(last));

        toolbar.handle_event(&down(first));
        assert_eq!(toolbar.pressed(), Some(first));
        assert!(
            !toolbar
                .handle_event(&up(last))
                .contains(&Effect::Activated(first))
        );
        assert_eq!(
            toolbar.handle_event(&semantic(last, SemanticAction::Click)),
            [Effect::Activated(last)]
        );
        assert_eq!(toolbar.focused(), Some(first));
        assert!(
            toolbar
                .handle_event(&semantic(last, SemanticAction::Focus))
                .contains(&Effect::SetFocus(last))
        );
        toolbar.handle_event(&down(last));
        toolbar.handle_event(&InputEvent::WindowFocused(false));
        assert!(toolbar.handle_event(&up(last)).is_empty());
    }
}
