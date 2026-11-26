//! Primitive `RadioGroup`: Ghép `RovingFocus` + `SelectionModel::Single` + `PressBehavior`.
//! Theo chuẩn WAI-ARIA APG: Nhấn phím mũi tên (`←/→/↑/↓`) vừa di chuyển focus vừa **chọn ngay**
//! mục radio đó; nhấn `Tab` khi chưa focus sẽ vào đúng mục đang được chọn.
//!
//! Spec: W3C WAI-ARIA APG Radio Group Pattern

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel,
};

#[derive(Debug, Clone)]
pub struct RadioGroup {
    items: Vec<FocusItem>,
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

    fn is_enabled(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let valid = target.filter(|id| self.is_enabled(*id));
                let mut effects = self.focus.set_focused(valid);
                effects.extend(self.press.pointer_down(*button, valid));
                effects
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
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                    // Chuẩn RadioGroup: cả 4 phím mũi tên đều điều hướng và tự động chọn mục mới.
                    let mapped = match key {
                        Key::ArrowUp => &Key::ArrowLeft,
                        Key::ArrowDown => &Key::ArrowRight,
                        other => other,
                    };
                    let mut effects = self.press.cancel();
                    let mut move_effects = self.focus.handle_key_down(key);
                    if move_effects.is_empty() {
                        move_effects = self.focus.handle_key_down(mapped);
                    }
                    effects.extend(move_effects);
                    if let Some(focused) = self.focus.focused() {
                        effects.extend(self.selection.select(focused));
                    }
                    effects
                }
                Key::Tab => {
                    if self.focus.focused().is_none() {
                        self.focus.set_focused(self.selection.first_selected())
                    } else {
                        Vec::new()
                    }
                }
                Key::Space => self.press.key_down(key, *repeat, self.focus.focused()),
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key: Key::Space } => {
                let mut effects = self.press.key_up(&Key::Space);
                if let Some(id) = self.focus.focused()
                    && effects.contains(&Effect::Activated(id))
                {
                    effects.extend(self.selection.select(id));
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
}
