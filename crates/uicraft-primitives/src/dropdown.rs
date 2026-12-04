//! Primitive `Dropdown`: Lắp ghép 6 behaviors từ Tầng 2 (`uicraft-behaviors`):
//! `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior` + `RovingFocus` + `Typeahead`
//! (+ `SelectionModel` để ghi nhớ giá trị đã chọn như một Select/Dropdown).
//!
//! Spec: W3C WAI-ARIA APG Menu Button Pattern

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, InputEvent, Key, NodeId, Orientation,
    PointerButton, PopupOptions, PopupPosition, PressBehavior, Rect, RovingFocus,
    RovingFocusOptions, ScrollModel, SelectionMode, SelectionModel, SemanticAction, Size, TimerId,
    Timestamp, Typeahead, TypeaheadItem, compute_popup_position,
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
    disabled: bool,
    popup_options: PopupOptions,
    scroll: ScrollModel,
    row_height: f64,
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

        // Menu navigation includes disabled actions. Activation checks the item separately.
        let focus_items = items
            .iter()
            .map(|item| FocusItem::enabled(item.id))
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
            typeahead: Typeahead::new(timer_id, 500).with_menu_navigation(),
            trigger_focused: false,
            disabled: false,
            popup_options: PopupOptions::default(),
            scroll: ScrollModel::new(menu_id, Size::default(), Size::default()),
            row_height: 0.0,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        let _ = self.set_disabled(disabled);
        self
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub const fn popup_options(&self) -> PopupOptions {
        self.popup_options
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn menu_id(&self) -> NodeId {
        self.menu_id
    }

    pub fn items(&self) -> &[TypeaheadItem] {
        &self.items
    }

    pub fn focused_item(&self) -> Option<NodeId> {
        self.is_open().then(|| self.focus.focused()).flatten()
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.trigger_id || id == self.menu_id || self.items.iter().any(|item| item.id == id)
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            if self.is_open() {
                self.close_menu(false)
            } else if self.trigger_focused {
                self.set_trigger_focused(false)
            } else {
                self.press.cancel()
            }
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        if self.is_open() {
            return if focused {
                self.close_menu(true)
            } else {
                Vec::new()
            };
        }
        if self.trigger_focused == focused {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else {
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    pub fn open(&mut self, focus_last: bool) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.open_menu(focus_last)
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        self.close_menu(restore_focus)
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

    /// Synchronize the menu's scroll viewport with the mounted row geometry.
    pub fn set_menu_viewport(&mut self, row_height: f64, viewport_height: f64) {
        if self.row_height == row_height && self.scroll.viewport().height == viewport_height {
            return;
        }
        self.scroll = self.scroll_for_viewport(row_height, viewport_height);
        self.row_height = row_height;
    }

    /// Return the offset for a mounted viewport, including its first paint after a resize.
    pub fn menu_scroll_offset(&self, row_height: f64, viewport_height: f64) -> f64 {
        if self.row_height == row_height && self.scroll.viewport().height == viewport_height {
            return self.scroll.offset_y();
        }
        self.scroll_for_viewport(row_height, viewport_height)
            .offset_y()
    }

    fn scroll_for_viewport(&self, row_height: f64, viewport_height: f64) -> ScrollModel {
        let mut scroll = self.scroll.clone();
        let _ = scroll.set_sizes(
            Size {
                width: 0.0,
                height: viewport_height,
            },
            Size {
                width: 0.0,
                height: self.items.len() as f64 * row_height,
            },
        );
        if let Some(row) = self.focused_row(row_height) {
            let _ = scroll.scroll_into_view(row);
        }
        scroll
    }

    fn focused_row(&self, row_height: f64) -> Option<Rect> {
        let focused = self.focused_item()?;
        let index = self.items.iter().position(|item| item.id == focused)?;
        Some(Rect {
            y: index as f64 * row_height,
            height: row_height,
            ..Rect::default()
        })
    }

    fn reveal_focused(&mut self) -> Vec<Effect> {
        self.focused_row(self.row_height)
            .map_or_else(Vec::new, |row| self.scroll.scroll_into_view(row))
    }

    fn is_enabled_item(&self, id: NodeId) -> bool {
        self.items
            .iter()
            .any(|item| item.id == id && !item.disabled)
    }

    fn open_menu(&mut self, focus_last: bool) -> Vec<Effect> {
        let target = if focus_last {
            self.items.last()
        } else {
            self.items.first()
        };
        let Some(target) = target.map(|item| item.id) else {
            return self.press.cancel();
        };
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.open());
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        let _ = self.scroll.scroll_to(0.0, 0.0);
        effects.extend(self.focus.set_focused(Some(target)));
        effects.extend(self.reveal_focused());
        effects
    }

    fn toggle_menu(&mut self) -> Vec<Effect> {
        if self.is_open() {
            self.close_menu(true)
        } else {
            self.open_menu(false)
        }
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
        if self.disabled {
            return match event {
                InputEvent::WindowFocused(false) => {
                    if self.is_open() {
                        self.close_menu(false)
                    } else {
                        self.press.cancel()
                    }
                }
                _ => Vec::new(),
            };
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    self.press.pointer_down(*button, *target)
                } else if self.is_open() {
                    if let Some(id) = *target {
                        if self.is_enabled_item(id) {
                            let mut effects = self.typeahead.reset();
                            effects.extend(self.focus.set_focused(Some(id)));
                            effects.extend(self.press.pointer_down(*button, Some(id)));
                            effects
                        } else if id == self.menu_id || self.items.iter().any(|item| item.id == id)
                        {
                            // Click on menu frame or disabled menu item -> keep menu open.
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
                        self.set_trigger_focused(false)
                    } else {
                        self.press.cancel()
                    }
                }
            }

            InputEvent::PointerUp { button, target, .. } if *button == PointerButton::Primary => {
                let valid = target.filter(|id| *id == self.trigger_id || self.is_enabled_item(*id));
                let mut effects = self.press.pointer_up(*button, valid);
                self.finish_activation(&mut effects);
                effects
            }

            InputEvent::PointerWheel {
                delta_y,
                target: Some(id),
                ..
            } if self.is_open() && *id != self.trigger_id && self.contains(*id) => {
                self.scroll.scroll_by(0.0, -*delta_y)
            }

            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if modifiers.ctrl || modifiers.alt || modifiers.meta {
                    return Vec::new();
                }
                if self.is_open() {
                    self.handle_key_when_open(key, *repeat, now)
                } else {
                    self.handle_key_when_closed(key, *repeat)
                }
            }

            InputEvent::KeyUp { key } => {
                let mut effects = self.press.key_up(key);
                self.finish_activation(&mut effects);
                effects
            }

            InputEvent::SemanticAction { target, action } => {
                if *target == self.trigger_id {
                    match action {
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        SemanticAction::Click => self.toggle_menu(),
                        _ => Vec::new(),
                    }
                } else if self.is_open() && self.items.iter().any(|item| item.id == *target) {
                    match action {
                        SemanticAction::Focus => {
                            let mut effects = self.typeahead.reset();
                            effects.extend(self.press.cancel());
                            effects.extend(self.focus.set_focused(Some(*target)));
                            effects.extend(self.reveal_focused());
                            effects
                        }
                        SemanticAction::Click if self.is_enabled_item(*target) => {
                            let mut effects = self.press.cancel();
                            effects.push(Effect::Activated(*target));
                            self.finish_activation(&mut effects);
                            effects
                        }
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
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
            Key::Tab => self.set_trigger_focused(true),
            Key::Escape => self.set_trigger_focused(false),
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
                effects.extend(self.reveal_focused());
                effects
            }
            Key::Enter | Key::Space => self.press.key_down(
                key,
                repeat,
                self.focus.focused().filter(|id| self.is_enabled_item(*id)),
            ),
            Key::Character(text) if !repeat => {
                let result =
                    self.typeahead
                        .handle_char(text, now, &self.items, self.focus.focused());
                let mut effects = result.effects;
                if let Some(matched) = result.matched {
                    effects.extend(self.press.cancel());
                    effects.extend(self.focus.set_focused(Some(matched)));
                    effects.extend(self.reveal_focused());
                }
                effects
            }
            _ => Vec::new(),
        }
    }

    fn finish_activation(&mut self, effects: &mut Vec<Effect>) {
        if effects.contains(&Effect::Activated(self.trigger_id)) {
            effects.extend(self.toggle_menu());
        } else if self.is_open()
            && let Some(chosen) = effects.iter().find_map(|effect| match effect {
                Effect::Activated(id) if self.is_enabled_item(*id) => Some(*id),
                _ => None,
            })
        {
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
    fn trigger_activates_on_release_and_escape_restores_focus() {
        let mut dd = sample_dropdown();
        let down = InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        };
        let up = |target| InputEvent::PointerUp {
            position: Default::default(),
            button: PointerButton::Primary,
            target,
        };
        dd.handle_event(&down, Timestamp(0));
        assert!(dd.is_trigger_pressed());
        assert!(!dd.is_open());
        dd.handle_event(&up(None), Timestamp(5));
        assert!(!dd.is_trigger_pressed());
        assert!(!dd.is_open());

        dd.handle_event(&down, Timestamp(10));
        dd.handle_event(&up(Some(NodeId(1))), Timestamp(15));
        assert!(dd.is_open());
        assert!(dd.is_item_focused(NodeId(10)));
        dd.handle_event(&down, Timestamp(20));
        assert!(dd.is_trigger_pressed());
        assert!(dd.is_open());
        dd.handle_event(&up(None), Timestamp(25));
        assert!(dd.is_open());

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
        dd.open(false);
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

    fn dropdown_with_disabled() -> Dropdown {
        Dropdown::new(
            NodeId(1),
            NodeId(2),
            [
                DropdownItem {
                    id: NodeId(10),
                    label: "Edit".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(11),
                    label: "Duplicate".into(),
                    disabled: false,
                },
                DropdownItem {
                    id: NodeId(12),
                    label: "Archive".into(),
                    disabled: true,
                },
                DropdownItem {
                    id: NodeId(13),
                    label: "Delete".into(),
                    disabled: false,
                },
            ],
            TimerId(1),
        )
    }

    #[test]
    fn navigation_includes_disabled_items_and_blocks_their_activation() {
        let mut dd = dropdown_with_disabled();
        assert_eq!(dd.trigger_id(), NodeId(1));
        assert_eq!(dd.menu_id(), NodeId(2));
        assert_eq!(dd.items().len(), 4);
        assert!(dd.contains(NodeId(1)));
        assert!(dd.contains(NodeId(2)));
        assert!(dd.contains(NodeId(12)));
        assert!(!dd.contains(NodeId(99)));

        dd.open(false);
        assert!(dd.is_open());
        assert_eq!(dd.focused_item(), Some(NodeId(10)));

        // Clicking disabled item keeps menu open and preserves focused item.
        let eff = dd.handle_event(
            &InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(12)),
            },
            Timestamp(10),
        );
        assert!(eff.is_empty());
        assert!(dd.is_open());
        assert_eq!(dd.focused_item(), Some(NodeId(10)));
        let up_eff = dd.handle_event(
            &InputEvent::PointerUp {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(12)),
            },
            Timestamp(15),
        );
        assert!(up_eff.is_empty());
        assert!(dd.is_open());

        // Arrow keys include disabled entries and wrap.
        let key = |k: Key| InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers: uicraft_behaviors::Modifiers::default(),
        };
        dd.handle_event(&key(Key::ArrowDown), Timestamp(20));
        assert_eq!(dd.focused_item(), Some(NodeId(11)));
        dd.handle_event(&key(Key::ArrowDown), Timestamp(30));
        assert_eq!(dd.focused_item(), Some(NodeId(12)));
        for activation in [Key::Enter, Key::Space] {
            assert!(
                dd.handle_event(&key(activation.clone()), Timestamp(31))
                    .is_empty()
            );
            assert!(
                dd.handle_event(&InputEvent::KeyUp { key: activation }, Timestamp(32))
                    .is_empty()
            );
            assert!(dd.is_open());
        }
        dd.handle_event(&key(Key::ArrowDown), Timestamp(35));
        assert_eq!(dd.focused_item(), Some(NodeId(13)));
        dd.handle_event(&key(Key::ArrowDown), Timestamp(40));
        assert_eq!(dd.focused_item(), Some(NodeId(10)));

        dd.handle_event(&key(Key::ArrowUp), Timestamp(50));
        assert_eq!(dd.focused_item(), Some(NodeId(13)));
        dd.handle_event(&key(Key::ArrowUp), Timestamp(60));
        assert_eq!(dd.focused_item(), Some(NodeId(12)));

        // Home and End jump to first and last enabled items.
        dd.handle_event(&key(Key::Home), Timestamp(70));
        assert_eq!(dd.focused_item(), Some(NodeId(10)));
        dd.handle_event(&key(Key::End), Timestamp(80));
        assert_eq!(dd.focused_item(), Some(NodeId(13)));
        dd.handle_event(&key(Key::Character("a".into())), Timestamp(90));
        assert_eq!(dd.focused_item(), Some(NodeId(12)));
        dd.handle_event(&key(Key::Home), Timestamp(100));
        dd.handle_event(&key(Key::Character("d".into())), Timestamp(110));
        assert_eq!(dd.focused_item(), Some(NodeId(11)));
        dd.handle_event(&InputEvent::TimerFired(TimerId(1)), Timestamp(610));
        dd.handle_event(&key(Key::Character("d".into())), Timestamp(620));
        assert_eq!(dd.focused_item(), Some(NodeId(13)));
    }

    #[test]
    fn a_menu_with_only_disabled_actions_still_focuses_its_first_item() {
        let mut dd = Dropdown::new(
            NodeId(1),
            NodeId(2),
            [DropdownItem {
                id: NodeId(10),
                label: "Unavailable".into(),
                disabled: true,
            }],
            TimerId(1),
        );
        assert!(dd.open(false).contains(&Effect::SetFocus(NodeId(10))));
        assert!(dd.is_open());
        assert_eq!(dd.focused_item(), Some(NodeId(10)));
    }

    #[test]
    fn modifier_chords_ignored_while_shift_allowed() {
        let mut dd = dropdown_with_disabled();
        let ctrl = uicraft_behaviors::Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let shift = uicraft_behaviors::Modifiers {
            shift: true,
            ..Default::default()
        };

        assert!(
            dd.set_trigger_focused(true)
                .contains(&Effect::SetFocus(NodeId(1)))
        );
        // Ctrl+ArrowDown must not open menu.
        let eff = dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: ctrl,
            },
            Timestamp(0),
        );
        assert!(eff.is_empty());
        assert!(!dd.is_open());

        dd.open(false);
        assert_eq!(dd.focused_item(), Some(NodeId(10)));

        // Ctrl+A and Ctrl+Escape are ignored when open.
        assert!(
            dd.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Character("a".into()),
                    repeat: false,
                    modifiers: ctrl,
                },
                Timestamp(10),
            )
            .is_empty()
        );
        assert!(
            dd.handle_event(
                &InputEvent::KeyDown {
                    key: Key::Escape,
                    repeat: false,
                    modifiers: ctrl,
                },
                Timestamp(20),
            )
            .is_empty()
        );
        assert!(dd.is_open());

        // Shift+D uppercase typeahead works cleanly -> Duplicate (11).
        dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Character("D".into()),
                repeat: false,
                modifiers: shift,
            },
            Timestamp(30),
        );
        assert_eq!(dd.focused_item(), Some(NodeId(11)));

        // Shift+Tab closes menu without restoring focus.
        let tab_eff = dd.handle_event(
            &InputEvent::KeyDown {
                key: Key::Tab,
                repeat: false,
                modifiers: shift,
            },
            Timestamp(40),
        );
        assert!(!dd.is_open());
        assert!(!dd.is_trigger_focused());
        assert!(tab_eff.contains(&Effect::ClearFocus));
    }

    #[test]
    fn disabled_blocks_focus_and_opening_and_closes_open_menu() {
        let mut disabled_dd = dropdown_with_disabled().with_disabled(true);
        assert!(disabled_dd.is_disabled());
        assert!(disabled_dd.set_trigger_focused(true).is_empty());
        assert!(disabled_dd.open(false).is_empty());
        assert!(
            disabled_dd
                .handle_event(
                    &InputEvent::SemanticAction {
                        target: NodeId(1),
                        action: SemanticAction::Click,
                    },
                    Timestamp(0),
                )
                .is_empty()
        );
        assert!(!disabled_dd.is_open());

        let mut dd = dropdown_with_disabled();
        dd.open(false);
        assert!(dd.is_open());
        let close_eff = dd.set_disabled(true);
        assert!(dd.is_disabled());
        assert!(!dd.is_open());
        assert!(!dd.is_trigger_focused());
        assert!(close_eff.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false,
        }));
        assert!(close_eff.contains(&Effect::ClearFocus));

        dd.set_disabled(false);
        assert!(!dd.is_disabled());
        assert!(!dd.open(false).is_empty());
        assert!(dd.is_open());
    }

    #[test]
    fn semantic_actions_and_semantics_audit_closed_and_open() {
        use uicraft_behaviors::{Role, SemanticsNode, SemanticsTree, audit_semantics_tree};

        let mut dd = dropdown_with_disabled();
        let audit = |dd: &Dropdown, focused: Option<NodeId>| {
            let mut tree = SemanticsTree::new(NodeId(0)).with_focus(focused);
            let mut root_children = vec![dd.trigger_id()];
            tree.push(dd.trigger_semantics("Actions", Rect::default()));
            let popup = dd.popup_semantics("Actions", |_| Rect::default());
            if let Some(menu) = popup.first() {
                root_children.push(menu.id);
            }
            for node in popup {
                tree.push(node);
            }
            tree.push(
                SemanticsNode::new(NodeId(0), Role::Window, "Root").with_children(root_children),
            );
            assert!(
                audit_semantics_tree(&tree).is_empty(),
                "ARIA violations: {:?}",
                audit_semantics_tree(&tree)
            );
            tree
        };

        // Closed state audit.
        let closed = audit(&dd, None);
        let trig = closed.find(NodeId(1)).unwrap();
        assert_eq!(trig.role, Role::Button);
        assert_eq!(trig.has_popup, Some(uicraft_behaviors::PopupKind::Menu));
        assert_eq!(trig.expanded, Some(false));
        assert!(trig.controls.is_empty());
        assert!(closed.find(NodeId(2)).is_none());

        // SemanticAction::Focus focuses trigger.
        let focus_eff = dd.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Focus,
            },
            Timestamp(0),
        );
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(dd.is_trigger_focused());

        // SemanticAction::Click on trigger opens menu.
        let open_eff = dd.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Click,
            },
            Timestamp(10),
        );
        assert!(dd.is_open());
        assert!(open_eff.contains(&Effect::SetFocus(NodeId(10))));

        let opened = audit(&dd, dd.focused_item());
        let open_trig = opened.find(NodeId(1)).unwrap();
        assert_eq!(open_trig.expanded, Some(true));
        assert_eq!(open_trig.controls, [NodeId(2)]);
        let menu = opened.find(NodeId(2)).unwrap();
        assert_eq!(menu.role, Role::Menu);
        assert_eq!(menu.set_size, Some(4));
        assert_eq!(
            menu.children,
            [NodeId(10), NodeId(11), NodeId(12), NodeId(13)]
        );
        assert!(opened.find(NodeId(12)).unwrap().disabled);
        assert_eq!(opened.find(NodeId(13)).unwrap().pos_in_set, Some(4));

        // Assistive technology can focus disabled menu items.
        dd.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(12),
                action: SemanticAction::Focus,
            },
            Timestamp(20),
        );
        assert_eq!(dd.focused_item(), Some(NodeId(12)));
        assert!(
            audit(&dd, dd.focused_item())
                .find(NodeId(12))
                .unwrap()
                .focusable_when_disabled
        );
        dd.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(13),
                action: SemanticAction::Focus,
            },
            Timestamp(30),
        );
        assert_eq!(dd.focused_item(), Some(NodeId(13)));

        // SemanticAction::Click on disabled item keeps menu open.
        assert!(
            dd.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(12),
                    action: SemanticAction::Click,
                },
                Timestamp(40),
            )
            .is_empty()
        );
        assert!(dd.is_open());

        // SemanticAction::Click on enabled item activates, closes, and restores focus to trigger.
        let act_eff = dd.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::Click,
            },
            Timestamp(50),
        );
        assert!(act_eff.contains(&Effect::Activated(NodeId(11))));
        assert!(act_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(!dd.is_open());
        assert!(dd.is_trigger_focused());
        assert_eq!(dd.selected(), Some(NodeId(11)));
    }
}
