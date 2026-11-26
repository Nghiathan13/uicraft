//! Primitive `Popover`: Khung nội dung nổi (non-modal) gắn vào nút trigger.
//! Ghép `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! Đóng khi nhấn `Esc` (trả focus về trigger) hoặc click ra ngoài vùng trigger & content.
//!
//! Spec: W3C Open UI Popover + Radix `Popover`

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, Size, compute_popup_position,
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
            popup_options: PopupOptions::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_trigger_focused(&self) -> bool {
        self.trigger_focused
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
        if self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        self.disclosure.open()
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
                    self.trigger_focused = false;
                    vec![Effect::ClearFocus, Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::Escape if self.is_open() => self.close(true),
                Key::Tab if !self.is_open() && !self.trigger_focused => {
                    self.trigger_focused = true;
                    vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
                }
                Key::Enter | Key::Space if self.trigger_focused && !self.is_open() => {
                    self.press.key_down(key, *repeat, Some(self.trigger_id))
                }
                _ => Vec::new(),
            },
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.open());
                }
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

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
}
