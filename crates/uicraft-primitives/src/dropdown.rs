//! Primitive `Dropdown`: Lắp ghép 6 behaviors từ Tầng 2 (`uicraft-behaviors`):
//! `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior` + `RovingFocus` + `Typeahead`
//! (+ `SelectionModel` để ghi nhớ giá trị đã chọn như một Select/Dropdown).
//!
//! Spec: W3C WAI-ARIA APG Menu Button Pattern

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, InputEvent, Key, NodeId, Orientation,
    PointerButton, PopupOptions, PopupPosition, PressBehavior, Rect, RovingFocus,
    RovingFocusOptions, SelectionMode, SelectionModel, Size, TimerId, Timestamp, Typeahead,
    TypeaheadItem, compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct DropdownItem {
    pub id: NodeId,
    pub label: String,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Dropdown {
    pub(crate) trigger_id: NodeId,
    pub(crate) menu_id: NodeId,
    pub(crate) items: Vec<TypeaheadItem>,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    focus: RovingFocus,
    press: PressBehavior,
    selection: SelectionModel,
    typeahead: Typeahead,
    trigger_focused: bool,
    popup_options: PopupOptions,
}

impl Dropdown {
    pub fn new(
        trigger_id: NodeId,
        menu_id: NodeId,
        items: impl IntoIterator<Item = DropdownItem>,
        timer_id: TimerId,
    ) -> Self {
        let items: Vec<TypeaheadItem> = items
            .into_iter()
            .map(|item| TypeaheadItem {
                id: item.id,
                label: item.label,
                disabled: item.disabled,
            })
            .collect();

        let focus_items = items
            .iter()
            .map(|item| FocusItem {
                id: item.id,
                disabled: item.disabled,
            })
            .collect();

        let first_enabled = items.iter().find(|i| !i.disabled).map(|i| i.id);

        Self {
            trigger_id,
            menu_id,
            items,
            disclosure: Disclosure::new(menu_id, false),
            recovery: FocusRecovery::new(),
            focus: RovingFocus::new(
                focus_items,
                RovingFocusOptions {
                    orientation: Orientation::Vertical,
                    loop_navigation: true,
                },
            ),
            press: PressBehavior::new(),
            selection: SelectionModel::new(SelectionMode::Single, false)
                .with_initial(first_enabled),
            typeahead: Typeahead::new(timer_id, 500),
            trigger_focused: false,
            popup_options: PopupOptions::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub fn is_trigger_focused(&self) -> bool {
        !self.is_open() && self.trigger_focused
    }

    pub fn is_trigger_pressed(&self) -> bool {
        self.press.is_pressed(self.trigger_id)
    }

    pub fn is_item_focused(&self, id: NodeId) -> bool {
        self.is_open() && self.focus.focused() == Some(id)
    }

    pub fn is_item_selected(&self, id: NodeId) -> bool {
        self.selection.is_selected(id)
    }

    pub fn is_item_pressed(&self, id: NodeId) -> bool {
        self.press.is_pressed(id)
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn typeahead_query(&self) -> &str {
        self.typeahead.query()
    }

    /// Ủy quyền tính toán vị trí popup cho behavior `compute_popup_position` ở Tầng 2.
    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, popup_size, viewport, self.popup_options)
    }

    fn is_enabled_item(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    fn open_menu(&mut self, focus_last: bool) -> Vec<Effect> {
        let mut effects = self.disclosure.open();
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;

        // Mở menu bằng ArrowUp -> focus mục cuối; mở bình thường -> focus mục đang selected hoặc mục đầu.
        let initial_target = if focus_last {
            self.items.iter().rev().find(|i| !i.disabled).map(|i| i.id)
        } else {
            self.selection
                .first_selected()
                .or_else(|| self.items.iter().find(|i| !i.disabled).map(|i| i.id))
        };
        effects.extend(self.focus.set_focused(initial_target));
        effects
    }

    fn close_menu(&mut self, restore_focus: bool) -> Vec<Effect> {
        let mut effects = self.typeahead.reset();
        effects.extend(self.press.cancel());
        effects.extend(self.focus.set_focused(None));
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

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    // Bấm vào trigger -> bật hoặc tắt menu.
                    if self.is_open() {
                        self.close_menu(true)
                    } else {
                        self.open_menu(false)
                    }
                } else if self.is_open() {
                    if let Some(id) = *target {
                        if self.is_enabled_item(id) {
                            let mut effects = self.typeahead.reset();
                            effects.extend(self.focus.set_focused(Some(id)));
                            effects.extend(self.press.pointer_down(*button, Some(id)));
                            effects
                        } else if id == self.menu_id {
                            // Bấm vào viền/khoảng trống bên trong khung menu -> giữ menu mở.
                            Vec::new()
                        } else {
                            // Bấm ra ngoài -> đóng menu, không cướp lại focus.
                            self.close_menu(false)
                        }
                    } else {
                        // Bấm ra nền trống ngoài menu -> đóng menu.
                        self.close_menu(false)
                    }
                } else {
                    // Menu đang đóng và bấm ra ngoài trigger -> bỏ focus trigger.
                    if self.trigger_focused {
                        self.trigger_focused = false;
                        vec![Effect::ClearFocus, Effect::RequestRedraw]
                    } else {
                        Vec::new()
                    }
                }
            }

            InputEvent::PointerUp { button, target, .. } if *button == PointerButton::Primary => {
                if !self.is_open() {
                    return self.press.pointer_up(*button, *target);
                }
                let valid = target.filter(|id| self.is_enabled_item(*id));
                let mut effects = self.press.pointer_up(*button, valid);
                self.finish_item_activation(&mut effects);
                effects
            }

            InputEvent::KeyDown { key, repeat, .. } => {
                if self.is_open() {
                    self.handle_key_when_open(key, *repeat, now)
                } else {
                    self.handle_key_when_closed(key, *repeat)
                }
            }

            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                if self.is_open() {
                    self.finish_item_activation(&mut effects);
                } else if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.open_menu(false));
                }
                effects
            }

            InputEvent::TimerFired(id) => self.typeahead.handle_timer(*id),

            InputEvent::WindowFocused(false) => {
                if self.is_open() {
                    self.close_menu(false)
                } else {
                    self.press.cancel()
                }
            }

            _ => Vec::new(),
        }
    }

    fn handle_key_when_closed(&mut self, key: &Key, repeat: bool) -> Vec<Effect> {
        match key {
            Key::Tab => {
                if !self.trigger_focused {
                    self.trigger_focused = true;
                    vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            Key::Escape => {
                if self.trigger_focused {
                    self.trigger_focused = false;
                    vec![Effect::ClearFocus, Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            Key::ArrowDown if self.trigger_focused => self.open_menu(false),
            Key::ArrowUp if self.trigger_focused => self.open_menu(true),
            Key::Enter | Key::Space if self.trigger_focused => {
                self.press.key_down(key, repeat, Some(self.trigger_id))
            }
            _ => Vec::new(),
        }
    }

    fn handle_key_when_open(&mut self, key: &Key, repeat: bool, now: Timestamp) -> Vec<Effect> {
        match key {
            Key::Escape => self.close_menu(true),
            Key::Tab => self.close_menu(false),
            Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => {
                let mut effects = self.typeahead.reset();
                effects.extend(self.press.cancel());
                effects.extend(self.focus.handle_key_down(key));
                effects
            }
            Key::Enter | Key::Space => self.press.key_down(key, repeat, self.focus.focused()),
            Key::Character(text) if !repeat => {
                let result =
                    self.typeahead
                        .handle_char(text, now, &self.items, self.focus.focused());
                let mut effects = result.effects;
                if let Some(matched) = result.matched {
                    effects.extend(self.focus.set_focused(Some(matched)));
                }
                effects
            }
            _ => Vec::new(),
        }
    }

    fn finish_item_activation(&mut self, effects: &mut Vec<Effect>) {
        let activated: Vec<NodeId> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Activated(id) if self.is_enabled_item(*id) => Some(*id),
                _ => None,
            })
            .collect();

        if let Some(&chosen) = activated.first() {
            effects.extend(self.selection.select(chosen));
            // Chọn xong thì đóng menu và trả focus về nút Trigger!
            effects.extend(self.close_menu(true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dropdown() -> Dropdown {
        Dropdown::new(
            NodeId(1),
            NodeId(2),
            [
                DropdownItem {
                    id: NodeId(10),
                    label: "Production".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(11),
                    label: "Staging".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(12),
                    label: "Preview".into(),
                    disabled: false,
                },
            ],
            TimerId(1),
        )
    }

    #[test]
    fn escape_closes_menu_and_restores_focus_to_trigger() {
        let mut dd = sample_dropdown();

        // Click trigger -> mở menu, focus vào mục đang chọn (Production).
        dd.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            Timestamp(0),
        );
        assert!(dd.is_open());
        assert!(dd.is_item_focused(NodeId(10)));

        // Nhấn Esc -> đóng menu + trả focus về Trigger (NodeId(1)).
        let effects = dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(50),
        );
        assert!(!dd.is_open());
        assert!(dd.is_trigger_focused());
        assert!(effects.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn outside_click_closes_menu_without_stealing_focus() {
        let mut dd = sample_dropdown();
        dd.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            Timestamp(0),
        );
        assert!(dd.is_open());

        // Click vùng trống bên ngoài -> đóng menu và không focus lại trigger.
        dd.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: None,
            },
            Timestamp(100),
        );
        assert!(!dd.is_open());
        assert!(!dd.is_trigger_focused());
    }

    #[test]
    fn arrow_and_enter_selects_item_closes_and_restores_focus() {
        let mut dd = sample_dropdown();

        // Tab -> focus trigger -> ArrowDown mở menu.
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Tab,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(0),
        );
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(10),
        );
        assert!(dd.is_open());

        // ArrowDown sang Staging -> Enter chọn Staging.
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(20),
        );
        assert!(dd.is_item_focused(NodeId(11)));

        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Enter,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(30),
        );
        let effects = dd.handle_event(&InputEvent::KeyUp { key: Key::Enter }, Timestamp(40));

        assert_eq!(dd.selected(), Some(NodeId(11)));
        assert!(!dd.is_open());
        assert!(dd.is_trigger_focused());
        assert!(effects.contains(&Effect::SelectionChanged(vec![NodeId(11)])));
    }

    #[test]
    fn arrow_up_opens_at_last_item_and_window_blur_closes() {
        let mut dd = sample_dropdown();
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Tab,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(0),
        );
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowUp,
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(10),
        );
        assert!(dd.is_open());
        assert!(dd.is_item_focused(NodeId(12))); // Preview (mục cuối)

        // Gõ "s" trong menu -> nhảy tới Staging (NodeId(11)).
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("s".into()),
                repeat: false,
                modifiers: uicraft_behaviors::Modifiers::default(),
            },
            Timestamp(20),
        );
        assert!(dd.is_item_focused(NodeId(11)));

        // Mất focus cửa sổ -> tự đóng menu.
        dd.handle_event(&InputEvent::WindowFocused(false), Timestamp(30));
        assert!(!dd.is_open());
    }
}
