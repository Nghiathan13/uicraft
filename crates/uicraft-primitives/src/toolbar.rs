//! Primitive `Toolbar`: Ghép `RovingFocus` + `PressBehavior` từ Tầng 2 (`uicraft-behaviors`).
//!
//! Spec: W3C WAI-ARIA APG Toolbar Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions,
};

#[derive(Debug, Clone)]
pub struct Toolbar {
    focus: RovingFocus,
    press: PressBehavior,
}

impl Toolbar {
    pub fn horizontal(item_ids: impl IntoIterator<Item = NodeId>) -> Self {
        let items = item_ids.into_iter().map(FocusItem::enabled).collect();
        Self {
            focus: RovingFocus::new(
                items,
                RovingFocusOptions {
                    orientation: Orientation::Horizontal,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
        }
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

    /// Nhận sự kiện trừu tượng từ Adapter và trả về danh sách `Effect` cần thực thi.
    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } => {
                let mut effects = Vec::new();
                if *button == PointerButton::Primary {
                    effects.extend(self.focus.set_focused(*target));
                    effects.extend(self.press.pointer_down(*button, *target));
                }
                effects
            }
            InputEvent::PointerUp { button, target, .. } => self.press.pointer_up(*button, *target),
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.handle_key_down(key));
                    effects
                }
                Key::Tab => {
                    if self.focus.focused().is_none() {
                        self.focus.handle_key_down(&Key::Home)
                    } else {
                        self.focus.handle_key_down(&Key::ArrowRight)
                    }
                }
                Key::Escape => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.set_focused(None));
                    effects
                }
                Key::Space | Key::Enter => self.press.key_down(key, *repeat, self.focus.focused()),
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key } => self.press.key_up(key),
            InputEvent::WindowFocused(false) => self.press.cancel(),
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
}
