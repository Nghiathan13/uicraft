//! Primitive `Resizable`: Chia 2 panel kéo giãn bằng thanh ngăn (Splitter) bọc `ResizableBehavior`.
//!
//! Spec: W3C WAI-ARIA APG Window Splitter Pattern

use uicraft_behaviors::{
    Effect, InputEvent, Modifiers, NodeId, Orientation, PointerButton, ResizableBehavior,
};

#[derive(Debug, Clone)]
pub struct Resizable {
    pub(crate) handle_id: NodeId,
    pub(crate) behavior: ResizableBehavior,
    focused: bool,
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
            focused: false,
        }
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

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.handle_id), Effect::RequestRedraw]
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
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
            InputEvent::PointerUp { button, .. } => self.behavior.pointer_up(*button),
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers { shift, .. },
                ..
            } if self.focused => self.behavior.handle_key_down(key, *shift),
            InputEvent::WindowFocused(false) => self.behavior.cancel(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Key, Point};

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
}
