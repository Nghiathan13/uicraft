//! Primitive `Tabs`: Ghép 3 behavior từ Tầng 2 (`RovingFocus` + `PressBehavior` + `SelectionModel`).
//! Hỗ trợ cả 2 chuẩn WAI-ARIA:
//! - `Automatic`: di chuyển focus bằng mũi tên sẽ tự chọn luôn tab đó.
//! - `Manual`: mũi tên chỉ di chuyển focus ring; nhấn Enter/Space hoặc Click mới đổi tab đang chọn.
//!
//! Spec: W3C WAI-ARIA APG Tabs Pattern (Automatic & Manual Activation)

use uicraft_behaviors::{
    Effect, FocusItem, InputEvent, Key, NodeId, Orientation, PointerButton, PressBehavior,
    RovingFocus, RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabsActivationMode {
    Automatic,
    Manual,
}

#[derive(Debug, Clone)]
pub struct Tabs {
    tab_ids: Vec<NodeId>,
    focus: RovingFocus,
    press: PressBehavior,
    selection: SelectionModel,
    activation: TabsActivationMode,
    orientation: Orientation,
    host_managed_focus: bool,
}

impl Tabs {
    pub fn horizontal(
        tab_ids: impl IntoIterator<Item = NodeId>,
        activation: TabsActivationMode,
    ) -> Self {
        Self::new(tab_ids, Orientation::Horizontal, activation)
    }

    /// Vertical WAI-ARIA APG Tabs (`Orientation::Vertical`, navigated via `ArrowUp`/`ArrowDown`/`Home`/`End`).
    /// Ideal for desktop navigation sidebars switching views/panels.
    pub fn vertical(
        tab_ids: impl IntoIterator<Item = NodeId>,
        activation: TabsActivationMode,
    ) -> Self {
        Self::new(tab_ids, Orientation::Vertical, activation)
    }

    pub fn new(
        tab_ids: impl IntoIterator<Item = NodeId>,
        orientation: Orientation,
        activation: TabsActivationMode,
    ) -> Self {
        let ids: Vec<NodeId> = tab_ids.into_iter().collect();
        let initial = ids.first().copied();
        let items = ids.iter().copied().map(FocusItem::enabled).collect();

        Self {
            tab_ids: ids,
            focus: RovingFocus::new(
                items,
                RovingFocusOptions {
                    orientation,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
            selection: SelectionModel::new(SelectionMode::Single, false).with_initial(initial),
            activation,
            orientation,
            host_managed_focus: false,
        }
    }

    /// Let the host place sequential focus on the selected tab and move it out of the tab list.
    /// Arrow keys and activation keys still operate within the focused tab list.
    pub fn with_host_focus_management(mut self) -> Self {
        self.host_managed_focus = true;
        self
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.tab_ids.contains(&id)
    }

    /// Tab IDs in declaration order for owners that manage sequential focus.
    pub fn tab_ids(&self) -> &[NodeId] {
        &self.tab_ids
    }

    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub fn set_focused(&mut self, id: Option<NodeId>) -> Vec<Effect> {
        let mut effects = self.focus.set_focused(id);
        if !effects.is_empty() {
            self.press.cancel_into(&mut effects);
        }
        effects
    }

    pub fn select(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.contains(id) {
            return Vec::new();
        }
        self.selection.select(id)
    }

    /// Clear selection while a view outside this tab list is active.
    pub fn clear_selection(&mut self) -> Vec<Effect> {
        self.selection.clear()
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
                    let owned_target = target.filter(|id| self.contains(*id));
                    if let Some(id) = owned_target {
                        effects.extend(self.focus.set_focused(Some(id)));
                        effects.extend(self.press.pointer_down(*button, Some(id)));
                    } else if self.focus.focused().is_some() {
                        effects.extend(self.press.cancel());
                        effects.extend(self.focus.set_focused(None));
                    }
                }
                effects
            }
            InputEvent::PointerUp { button, target, .. } => {
                let owned_target = target.filter(|id| self.contains(*id));
                let mut effects = self.press.pointer_up(*button, owned_target);
                self.select_if_activated(&mut effects);
                effects
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if self.host_managed_focus
                    && (self.focused().is_none()
                        || *key == Key::Tab
                        || modifiers.ctrl
                        || modifiers.alt
                        || modifiers.meta)
                {
                    return Vec::new();
                }
                let is_nav_key = match self.orientation {
                    Orientation::Horizontal => {
                        matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End)
                    }
                    Orientation::Vertical => {
                        matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End)
                    }
                };
                if is_nav_key
                    && (self.orientation == Orientation::Horizontal
                        || self.focus.focused().is_some())
                {
                    let mut effects = self.press.cancel();
                    effects.extend(self.focus.handle_key_down(key));
                    if self.activation == TabsActivationMode::Automatic
                        && let Some(focused) = self.focus.focused()
                    {
                        effects.extend(self.selection.select(focused));
                    }
                    return effects;
                }
                match key {
                    Key::Tab => {
                        if self.focus.focused().is_none() {
                            let entry = self.selected().or_else(|| {
                                if modifiers.shift {
                                    self.tab_ids.last().copied()
                                } else {
                                    self.tab_ids.first().copied()
                                }
                            });
                            self.set_focused(entry)
                        } else {
                            let step = match (self.orientation, modifiers.shift) {
                                (Orientation::Horizontal, false) => Key::ArrowRight,
                                (Orientation::Horizontal, true) => Key::ArrowLeft,
                                (Orientation::Vertical, false) => Key::ArrowDown,
                                (Orientation::Vertical, true) => Key::ArrowUp,
                            };
                            let mut effects = self.press.cancel();
                            self.focus.handle_key_down_into(&step, &mut effects);
                            effects
                        }
                    }
                    Key::Escape => {
                        let mut effects = self.press.cancel();
                        effects.extend(self.focus.set_focused(None));
                        effects
                    }
                    Key::Space | Key::Enter => {
                        self.press.key_down(key, *repeat, self.focus.focused())
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                self.select_if_activated(&mut effects);
                effects
            }
            InputEvent::SemanticAction { target, action } if self.contains(*target) => match action
            {
                SemanticAction::Focus => {
                    let mut effects = self.set_focused(Some(*target));
                    if self.activation == TabsActivationMode::Automatic {
                        effects.extend(self.select(*target));
                    }
                    effects
                }
                SemanticAction::Click => {
                    let mut effects = self.set_focused(Some(*target));
                    effects.push(Effect::Activated(*target));
                    effects.extend(self.select(*target));
                    effects
                }
                _ => Vec::new(),
            },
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
    fn external_view_can_clear_selection_and_keep_the_tab_list_keyboard_accessible() {
        let first = NodeId(10);
        let second = NodeId(11);
        let mut tabs = Tabs::vertical([first, second], TabsActivationMode::Automatic);
        assert!(
            tabs.clear_selection()
                .contains(&Effect::SelectionChanged(Vec::new()))
        );
        assert!(tabs.select(NodeId(99)).is_empty());
        assert_eq!(tabs.selected(), None);
        let key = |key| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Default::default(),
        };
        assert!(
            tabs.handle_event(&key(Key::Tab))
                .contains(&Effect::SetFocus(first))
        );
        assert_eq!(tabs.selected(), None);
        assert!(
            tabs.handle_event(&key(Key::ArrowDown))
                .contains(&Effect::SelectionChanged(vec![second]))
        );
    }

    #[test]
    fn reverse_tab_traversal_and_external_focus_move_keep_selection_separate() {
        let [first, middle, last] = [NodeId(1), NodeId(2), NodeId(3)];
        let mut tabs = Tabs::horizontal([first, middle, last], TabsActivationMode::Automatic);
        assert_eq!(tabs.tab_ids(), &[first, middle, last]);
        tabs.clear_selection();
        let shift_tab = InputEvent::KeyDown {
            key: Key::Tab,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers {
                shift: true,
                ..Default::default()
            },
        };
        assert!(
            tabs.handle_event(&shift_tab)
                .contains(&Effect::SetFocus(last))
        );
        assert!(
            tabs.handle_event(&shift_tab)
                .contains(&Effect::SetFocus(middle))
        );
        assert_eq!(tabs.selected(), None);

        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Default::default(),
        });
        assert!(tabs.is_pressed(middle));
        tabs.set_focused(Some(first));
        assert!(!tabs.is_pressed(middle));
        assert!(
            tabs.handle_event(&InputEvent::KeyUp { key: Key::Space })
                .is_empty()
        );
        assert_eq!(tabs.selected(), None);
    }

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

    #[test]
    fn vertical_tabs_navigate_with_up_down_home_end_for_sidebar() {
        let mut tabs = Tabs::vertical(
            [NodeId(10), NodeId(11), NodeId(12)],
            TabsActivationMode::Automatic,
        );
        assert_eq!(tabs.orientation(), Orientation::Vertical);
        tabs.set_focused(Some(NodeId(10)));

        let eff = tabs.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert!(eff.contains(&Effect::SelectionChanged(vec![NodeId(11)])));
        assert_eq!(tabs.selected(), Some(NodeId(11)));

        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::End,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert_eq!(tabs.selected(), Some(NodeId(12)));

        tabs.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowUp,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        });
        assert_eq!(tabs.selected(), Some(NodeId(11)));
    }

    #[test]
    fn host_managed_tabs_leave_sequential_focus_to_the_host_in_both_modes() {
        let [first, last] = [NodeId(1), NodeId(2)];
        let key_down = |key| InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers: Default::default(),
        };
        for mode in [TabsActivationMode::Automatic, TabsActivationMode::Manual] {
            for (orientation, previous, wrong_axis) in [
                (Orientation::Horizontal, Key::ArrowLeft, Key::ArrowUp),
                (Orientation::Vertical, Key::ArrowUp, Key::ArrowLeft),
            ] {
                let mut tabs =
                    Tabs::new([first, last], orientation, mode).with_host_focus_management();
                assert!(tabs.handle_event(&key_down(previous.clone())).is_empty());
                assert!(tabs.handle_event(&key_down(Key::Tab)).is_empty());
                assert_eq!(tabs.focused(), None);
                tabs.set_focused(tabs.selected());
                assert!(tabs.handle_event(&key_down(wrong_axis)).is_empty());
                tabs.handle_event(&key_down(previous));
                assert_eq!(tabs.focused(), Some(last));
                assert!(tabs.handle_event(&key_down(Key::Tab)).is_empty());
                assert!(
                    tabs.handle_event(&InputEvent::KeyDown {
                        key: Key::Tab,
                        repeat: false,
                        modifiers: uicraft_behaviors::Modifiers {
                            shift: true,
                            ..Default::default()
                        },
                    })
                    .is_empty()
                );
                if mode == TabsActivationMode::Manual {
                    assert_eq!(tabs.selected(), Some(first));
                    tabs.handle_event(&key_down(Key::Space));
                    assert_eq!(tabs.selected(), Some(first));
                    tabs.handle_event(&InputEvent::KeyUp { key: Key::Space });
                }
                assert_eq!(tabs.selected(), Some(last));
                tabs.set_focused(None);
                assert_eq!(tabs.focused(), None);
                assert_eq!(tabs.selected(), Some(last));
            }
        }
    }

    #[test]
    fn semantic_focus_only_selects_automatically_and_click_selects_in_manual_mode() {
        let [first, last] = [NodeId(1), NodeId(2)];
        let focus = InputEvent::SemanticAction {
            target: last,
            action: SemanticAction::Focus,
        };
        let mut automatic = Tabs::horizontal([first, last], TabsActivationMode::Automatic);
        automatic.handle_event(&focus);
        assert_eq!(automatic.focused(), Some(last));
        assert_eq!(automatic.selected(), Some(last));

        let mut manual = Tabs::horizontal([first, last], TabsActivationMode::Manual);
        manual.handle_event(&focus);
        assert_eq!(manual.focused(), Some(last));
        assert_eq!(manual.selected(), Some(first));
        let effects = manual.handle_event(&InputEvent::SemanticAction {
            target: last,
            action: SemanticAction::Click,
        });
        assert!(effects.contains(&Effect::Activated(last)));
        assert_eq!(manual.selected(), Some(last));
    }
}
