//! Primitive `Tabs`: Ghép 3 behavior từ Tầng 2 (`RovingFocus` + `PressBehavior` + `SelectionModel`).
//! Hỗ trợ cả 2 chuẩn WAI-ARIA:
//! - `Automatic`: di chuyển focus bằng mũi tên sẽ tự chọn luôn tab đó.
//! - `Manual`: mũi tên chỉ di chuyển focus ring; nhấn Enter/Space hoặc Click mới đổi tab đang chọn.
//!
//! Spec: W3C WAI-ARIA APG Tabs Pattern (Automatic & Manual Activation)

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabsActivationMode {
    Automatic,
    Manual,
}

#[derive(Debug, Clone)]
pub struct Tabs {
    focus: RovingFocus,
    press: PressBehavior,
    selection: SelectionModel,
    activation: TabsActivationMode,
}

impl Tabs {
    pub fn horizontal(
        tab_ids: impl IntoIterator<Item = NodeId>,
        activation: TabsActivationMode,
    ) -> Self {
        let ids: Vec<NodeId> = tab_ids.into_iter().collect();
        let initial = ids.first().copied();
        let items = ids.into_iter().map(FocusItem::enabled).collect();

        Self {
            focus: RovingFocus::new(
                items,
                RovingFocusOptions {
                    orientation: Orientation::Horizontal,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
            selection: SelectionModel::new(SelectionMode::Single, false).with_initial(initial),
            activation,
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

    pub fn is_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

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
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                self.select_if_activated(&mut effects);
                effects
            }
            InputEvent::KeyDown { key, repeat, .. } => match key {
                Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.handle_key_down(key));
                    if self.activation == TabsActivationMode::Automatic
                        && let Some(focused) = self.focus.focused()
                    {
                        effects.extend(self.selection.select(focused));
                    }
                    effects
                }
                Key::Tab => {
                    // Khi chưa focus tab nào, nhấn Tab sẽ đưa focus vào đúng tab đang được chọn.
                    if self.focus.focused().is_none() {
                        self.focus.set_focused(self.selection.first_selected())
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
            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                self.select_if_activated(&mut effects);
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            _ => Vec::new(),
        }
    }

    fn select_if_activated(&mut self, effects: &mut Vec<Effect>) {
        let activated: Vec<NodeId> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Activated(id) => Some(*id),
                _ => None,
            })
            .collect();

        for id in activated {
            effects.extend(self.selection.select(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_tabs_separates_focus_from_selection() {
        let mut tabs = Tabs::horizontal(
            [NodeId(1), NodeId(2), NodeId(3)],
            TabsActivationMode::Manual,
        );
        assert_eq!(tabs.selected(), Some(NodeId(1)));
        assert_eq!(tabs.focused(), None);

        // Nhấn Tab -> focus vào tab đang chọn (NodeId(1)).
        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert_eq!(tabs.focused(), Some(NodeId(1)));

        // Nhấn ArrowRight -> focus nhảy sang NodeId(2), nhưng selected vẫn là NodeId(1)!
        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert_eq!(tabs.focused(), Some(NodeId(2)));
        assert_eq!(tabs.selected(), Some(NodeId(1)));

        // Nhấn Enter xuống và thả -> selected đổi sang NodeId(2).
        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        let effects = tabs.handle_event(&InputEvent::KeyUp { key: Key::Enter });
        assert!(effects.contains(&Effect::SelectionChanged(vec![NodeId(2)])));
        assert_eq!(tabs.selected(), Some(NodeId(2)));
    }

    #[test]
    fn automatic_tabs_selects_immediately_on_arrow() {
        let mut tabs = Tabs::horizontal(
            [NodeId(1), NodeId(2), NodeId(3)],
            TabsActivationMode::Automatic,
        );
        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        let effects = tabs.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert!(effects.contains(&Effect::SelectionChanged(vec![NodeId(2)])));
        assert_eq!(tabs.selected(), Some(NodeId(2)));
    }
}
