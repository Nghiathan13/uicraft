//! Primitive `Select` chuẩn **WAI-ARIA APG Select-Only Combobox**:
//! - Giữ giá trị đang chọn (`selected_value()`, `selected_id()`).
//! - **Hỗ trợ Typeahead ngay cả khi đóng** (gõ ký tự khi focus vào trigger sẽ nhảy thẳng tới mục khớp,
//!   y hệt `<select>` bản địa trên macOS/Windows/Linux!).
//! - `with_apg_behavior` mở popup và duyệt mục khớp trước khi chốt giá trị.
//! - Khi đóng: `ArrowDown`/`ArrowUp`/`Enter`/`Space` mở danh sách và highlight mục đang chọn.
//! - Khi mở: `ArrowDown`/`ArrowUp`/`Home`/`End` duyệt mục, `Enter`/`Space` chốt chọn & phục hồi focus
//!   về trigger, `Escape` đóng giữ nguyên giá trị cũ.
//! - `Tab` chốt mục đang duyệt và để ứng dụng chuyển focus theo thứ tự của màn hình.
//! - Chuột chỉ kích hoạt trigger hoặc option khi thả trên đúng phần tử đã nhấn.
//! - Xuất đầy đủ `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::ComboBox` + `controls` + `active_descendant`
//!   + `Role::Listbox` + `Role::ListboxOption` với `pos_in_set`/`set_size` 1-based).
//!
//! Spec: W3C WAI-ARIA APG Select-Only Combobox Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, InputEvent, Key, NodeId, Orientation,
    PointerButton, PopupOptions, PopupPosition, PopupSide, PressBehavior, Rect, Role, RovingFocus,
    RovingFocusOptions, SelectionMode, SelectionModel, SemanticAction, SemanticsNode, Size,
    TimerId, Timestamp, Typeahead, TypeaheadItem, compute_popup_position,
};

#[derive(Debug, Clone)]
pub struct SelectOption {
    pub id: NodeId,
    pub value: String,
    pub label: Cow<'static, str>,
    pub disabled: bool,
}

#[derive(Debug, Clone)]
pub struct Select {
    trigger_id: NodeId,
    listbox_id: NodeId,
    options: Vec<SelectOption>,
    typeahead_items: Vec<TypeaheadItem>,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    highlight: RovingFocus,
    selection: SelectionModel,
    press: PressBehavior,
    typeahead: Typeahead,
    trigger_focused: bool,
    disabled: bool,
    popup_options: PopupOptions,
    apg_behavior: bool,
}

impl Select {
    pub fn new(
        trigger_id: NodeId,
        listbox_id: NodeId,
        options: impl IntoIterator<Item = SelectOption>,
        initial_selected: Option<NodeId>,
        timer_id: TimerId,
    ) -> Self {
        let options: Vec<SelectOption> = options.into_iter().collect();
        let typeahead_items: Vec<TypeaheadItem> = options
            .iter()
            .map(|o| TypeaheadItem {
                id: o.id,
                label: o.label.to_string(),
                disabled: o.disabled,
            })
            .collect();
        let focus_items: Vec<FocusItem> = options
            .iter()
            .map(|o| FocusItem {
                id: o.id,
                disabled: o.disabled,
            })
            .collect();

        let valid_initial =
            initial_selected.filter(|id| options.iter().any(|o| o.id == *id && !o.disabled));

        let mut highlight = RovingFocus::new(
            focus_items,
            RovingFocusOptions {
                orientation: Orientation::Vertical,
                loop_navigation: false,
            },
        );
        if let Some(id) = valid_initial {
            let _ = highlight.set_focused(Some(id));
        }

        Self {
            trigger_id,
            listbox_id,
            options,
            typeahead_items,
            disclosure: Disclosure::new(listbox_id, false),
            recovery: FocusRecovery::new(),
            highlight,
            selection: SelectionModel::new(SelectionMode::Single, true).with_initial(valid_initial),
            press: PressBehavior::new(),
            typeahead: Typeahead::new(timer_id, 500),
            trigger_focused: false,
            disabled: false,
            popup_options: PopupOptions::default(),
            apg_behavior: false,
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    /// Wrap arrow navigation between the first and last enabled options.
    pub fn with_loop_navigation(mut self, loop_navigation: bool) -> Self {
        self.highlight.set_loop_navigation(loop_navigation);
        self
    }

    /// Follow the select-only combobox example, keeping the initial highlight on the trigger
    /// and opening the popup for typeahead before committing a value.
    pub fn with_apg_behavior(mut self) -> Self {
        self.apg_behavior = true;
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn listbox_id(&self) -> NodeId {
        self.listbox_id
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_trigger_focused(&self) -> bool {
        self.trigger_focused
    }

    /// Synchronize focus when the host moves into or out of this combobox.
    /// Leaving an open combobox commits its active option and releases focus to the host.
    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else if let Some(id) = self.highlighted_id() {
            self.commit_selection(id, false)
        } else if self.is_open() {
            self.close(false)
        } else {
            let mut effects = self.press.cancel();
            effects.extend(self.typeahead.reset());
            effects
        }
    }

    pub fn options(&self) -> &[SelectOption] {
        &self.options
    }

    pub fn selected_id(&self) -> Option<NodeId> {
        self.selection.first_selected()
    }

    pub fn selected_option(&self) -> Option<&SelectOption> {
        let id = self.selected_id()?;
        self.options.iter().find(|o| o.id == id)
    }

    pub fn selected_value(&self) -> Option<&str> {
        self.selected_option().map(|o| o.value.as_str())
    }

    pub fn highlighted_id(&self) -> Option<NodeId> {
        self.is_open().then(|| self.highlight.focused()).flatten()
    }

    pub fn is_trigger_pressed(&self) -> bool {
        self.press.is_pressed(self.trigger_id)
    }

    pub fn is_option_pressed(&self, id: NodeId) -> bool {
        self.is_open() && self.press.is_pressed(id)
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        let available_width = (viewport.width - 2.0 * self.popup_options.viewport_padding).max(0.0);
        let popup_size = Size {
            width: popup_size.width.min(available_width),
            ..popup_size
        };
        let position =
            compute_popup_position(trigger_rect, popup_size, viewport, self.popup_options);
        let padding = self.popup_options.viewport_padding;
        let gap = self.popup_options.offset;
        let height = match position.side {
            PopupSide::Bottom => {
                viewport.height - padding - trigger_rect.y - trigger_rect.height - gap
            }
            PopupSide::Top => trigger_rect.y - padding - gap,
        }
        .max(0.0);
        if popup_size.height <= height {
            return position;
        }
        compute_popup_position(
            trigger_rect,
            Size {
                height,
                ..popup_size
            },
            viewport,
            self.popup_options.with_side(position.side),
        )
    }

    fn is_option_enabled(&self, id: NodeId) -> bool {
        self.options.iter().any(|o| o.id == id && !o.disabled)
    }

    /// The roving item is a visual target and an active descendant of the trigger.
    fn highlight_effects(mut effects: Vec<Effect>) -> Vec<Effect> {
        effects.retain(|effect| !matches!(effect, Effect::SetFocus(_) | Effect::ClearFocus));
        effects
    }

    fn open(&mut self, focus_id: Option<NodeId>) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        let mut eff = self.disclosure.open();
        eff.extend(self.press.cancel());
        let target = if self.apg_behavior {
            focus_id
        } else {
            focus_id
                .or_else(|| self.selected_id())
                .or_else(|| self.options.iter().find(|o| !o.disabled).map(|o| o.id))
        };
        eff.extend(Self::highlight_effects(self.highlight.set_focused(target)));
        eff
    }

    fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return self.press.cancel();
        }
        let mut eff = self.disclosure.close();
        eff.extend(self.press.cancel());
        eff.extend(self.typeahead.reset());
        if restore_focus {
            self.trigger_focused = true;
            eff.extend(self.recovery.restore());
        } else {
            self.recovery.clear();
        }
        eff
    }

    fn commit_selection(&mut self, id: NodeId, restore_focus: bool) -> Vec<Effect> {
        if !self.is_option_enabled(id) {
            return Vec::new();
        }
        let mut eff = self.selection.select(id);
        let _ = self.highlight.set_focused(Some(id));
        eff.extend(self.close(restore_focus));
        eff
    }

    fn activate_trigger(&mut self) -> Vec<Effect> {
        if self.is_open() {
            return self.close(true);
        }
        let mut effects = self.set_trigger_focused(true);
        effects.extend(self.open(None));
        effects
    }

    fn move_highlight_page(&mut self, forward: bool) -> Vec<Effect> {
        let current = self
            .highlight
            .focused()
            .and_then(|id| self.options.iter().position(|option| option.id == id));
        if !forward && current.is_none() {
            return Self::highlight_effects(self.highlight.handle_key_down(&Key::Home));
        }
        let next = if forward {
            self.options[current.map_or(0, |index| index + 1)..]
                .iter()
                .filter(|option| !option.disabled)
                .take(10)
                .last()
        } else {
            self.options[..current.unwrap_or_default()]
                .iter()
                .rev()
                .filter(|option| !option.disabled)
                .take(10)
                .last()
        };
        next.map_or_else(Vec::new, |option| {
            Self::highlight_effects(self.highlight.set_focused(Some(option.id)))
        })
    }

    pub fn handle_event(&mut self, event: &InputEvent, now: Timestamp) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::TimerFired(tid) => {
                let _ = self.typeahead.handle_timer(*tid);
                Vec::new()
            }
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    self.press.pointer_down(*button, *target)
                } else if let Some(id) = *target
                    && self.is_open()
                    && self.is_option_enabled(id)
                {
                    let mut eff = if self.apg_behavior {
                        Vec::new()
                    } else {
                        Self::highlight_effects(self.highlight.set_focused(Some(id)))
                    };
                    eff.extend(self.press.pointer_down(*button, Some(id)));
                    eff
                } else if self.is_open()
                    && target.is_some_and(|id| {
                        id == self.listbox_id || self.options.iter().any(|option| option.id == id)
                    })
                {
                    Vec::new()
                } else {
                    self.set_trigger_focused(false)
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut eff = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && eff.contains(&Effect::Activated(id))
                {
                    if id == self.trigger_id {
                        return self.activate_trigger();
                    }
                    if self.is_open() {
                        eff.extend(self.commit_selection(id, true));
                    }
                }
                eff
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                self.set_trigger_focused(false)
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => self.close(true),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if !self.is_open() && !self.trigger_focused {
                    return Vec::new();
                }
                if self.apg_behavior
                    && (modifiers.ctrl
                        || modifiers.meta
                        || (modifiers.alt && !matches!(key, Key::ArrowUp | Key::ArrowDown)))
                {
                    return Vec::new();
                }

                if !self.is_open() {
                    match key {
                        Key::ArrowUp if self.apg_behavior && modifiers.alt => Vec::new(),
                        Key::ArrowUp if self.apg_behavior && !*repeat => {
                            let first = self
                                .options
                                .iter()
                                .find(|option| !option.disabled)
                                .map(|option| option.id);
                            self.open(first)
                        }
                        Key::ArrowDown | Key::ArrowUp | Key::Enter | Key::Space if !*repeat => {
                            self.open(None)
                        }
                        Key::Home => {
                            let first = self.options.iter().find(|o| !o.disabled).map(|o| o.id);
                            self.open(first)
                        }
                        Key::End => {
                            let last = self
                                .options
                                .iter()
                                .rev()
                                .find(|o| !o.disabled)
                                .map(|o| o.id);
                            self.open(last)
                        }
                        Key::Character(ch)
                            if !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
                        {
                            let m = self.typeahead.handle_char(
                                ch,
                                now,
                                &self.typeahead_items,
                                self.selected_id(),
                            );
                            let mut eff = m.effects;
                            if self.apg_behavior {
                                eff.extend(self.open(m.matched));
                            } else if let Some(id) = m.matched {
                                eff.extend(self.selection.select(id));
                                let _ = self.highlight.set_focused(Some(id));
                            }
                            eff
                        }
                        _ => Vec::new(),
                    }
                } else {
                    match key {
                        Key::Enter | Key::Space if !*repeat => {
                            if let Some(id) = self.highlight.focused() {
                                self.commit_selection(id, true)
                            } else {
                                self.close(true)
                            }
                        }
                        Key::ArrowUp if modifiers.alt => {
                            if let Some(id) = self.highlight.focused() {
                                self.commit_selection(id, true)
                            } else {
                                self.close(true)
                            }
                        }
                        Key::ArrowDown if self.apg_behavior && modifiers.alt => Vec::new(),
                        Key::PageDown if self.apg_behavior => self.move_highlight_page(true),
                        Key::PageUp if self.apg_behavior => self.move_highlight_page(false),
                        Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                            Self::highlight_effects(self.highlight.handle_key_down(key))
                        }
                        Key::Character(ch)
                            if !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
                        {
                            let m = self.typeahead.handle_char(
                                ch,
                                now,
                                &self.typeahead_items,
                                self.highlight.focused(),
                            );
                            let mut eff = m.effects;
                            if let Some(id) = m.matched {
                                eff.extend(Self::highlight_effects(
                                    self.highlight.set_focused(Some(id)),
                                ));
                            }
                            eff
                        }
                        _ => Vec::new(),
                    }
                }
            }
            InputEvent::SemanticAction { target, action } => {
                if *target == self.trigger_id {
                    match action {
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        SemanticAction::Click => self.activate_trigger(),
                        _ => Vec::new(),
                    }
                } else if self.is_open()
                    && self.is_option_enabled(*target)
                    && matches!(action, SemanticAction::Click)
                {
                    self.commit_selection(*target, true)
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => self.close(false),
            _ => Vec::new(),
        }
    }

    /// Xuất các `SemanticsNode` chuẩn WAI-ARIA 1.2 (`ComboBox` -> khi mở thêm `Listbox` & `ListboxOption`).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        listbox_bounds: Rect,
        option_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = self.popup_semantics(listbox_bounds, option_bounds);
        nodes.insert(0, self.trigger_semantics(label, trigger_bounds));
        nodes
    }

    pub fn trigger_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
    ) -> SemanticsNode {
        let mut trigger = SemanticsNode::new(self.trigger_id, Role::ComboBox, label)
            .with_bounds(trigger_bounds)
            .with_disabled(self.disabled)
            .with_expanded(self.is_open());
        if let Some(opt) = self.selected_option() {
            trigger = trigger.with_value_text(opt.label.as_ref());
        }
        if self.is_open() {
            trigger = trigger.with_controls([self.listbox_id]);
            if let Some(active) = self.highlighted_id() {
                trigger = trigger.with_active_descendant(active);
            }
        }
        trigger
    }

    pub fn popup_semantics(
        &self,
        listbox_bounds: Rect,
        option_bounds: impl Fn(NodeId) -> Rect,
    ) -> Vec<SemanticsNode> {
        if !self.is_open() {
            return Vec::new();
        }

        let mut nodes = Vec::with_capacity(self.options.len() + 2);
        let len = self.options.len();
        nodes.push(
            SemanticsNode::new(self.listbox_id, Role::Listbox, "Options")
                .with_bounds(listbox_bounds)
                .with_children(self.options.iter().map(|o| o.id))
                .with_set_size(len),
        );
        for (idx, opt) in self.options.iter().enumerate() {
            nodes.push(
                SemanticsNode::new(opt.id, Role::ListboxOption, opt.label.clone())
                    .with_bounds(option_bounds(opt.id))
                    .with_disabled(opt.disabled)
                    .with_selected(self.selected_id() == Some(opt.id))
                    .with_pos_in_set(idx + 1)
                    .with_set_size(len),
            );
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point};

    const TRIGGER: NodeId = NodeId(1);
    const POPUP: NodeId = NodeId(2);
    const FIRST: NodeId = NodeId(3);
    const SECOND: NodeId = NodeId(5);

    fn select() -> Select {
        Select::new(
            TRIGGER,
            POPUP,
            [
                (FIRST, "First", false),
                (NodeId(4), "Disabled", true),
                (SECOND, "Second", false),
            ]
            .map(|(id, label, disabled)| SelectOption {
                id,
                value: label.to_owned(),
                label: label.into(),
                disabled,
            }),
            Some(FIRST),
            TimerId(1),
        )
    }

    fn press_key(select: &mut Select, key: Key) -> Vec<Effect> {
        select.handle_event(
            &InputEvent::KeyDown {
                key,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(0),
        )
    }

    #[test]
    fn keyboard_highlight_retains_trigger_focus_until_tab_commits() {
        let mut select = select();
        assert!(
            select
                .set_trigger_focused(true)
                .contains(&Effect::SetFocus(TRIGGER))
        );
        press_key(&mut select, Key::Enter);
        let effects = press_key(&mut select, Key::ArrowDown);
        assert_eq!(effects, [Effect::RequestRedraw]);
        assert_eq!(select.highlighted_id(), Some(SECOND));
        assert_eq!(select.selected_id(), Some(FIRST));
        assert!(press_key(&mut select, Key::ArrowDown).is_empty());
        assert_eq!(
            select
                .trigger_semantics("Example", Rect::default())
                .active_descendant,
            Some(SECOND)
        );

        let effects = press_key(&mut select, Key::Escape);
        assert!(effects.contains(&Effect::SetFocus(TRIGGER)));
        assert_eq!(select.selected_id(), Some(FIRST));
        assert!(!select.is_open());

        press_key(&mut select, Key::Enter);
        press_key(&mut select, Key::ArrowDown);
        let effects = press_key(&mut select, Key::Tab);
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::SetFocus(_)))
        );
        assert_eq!(select.selected_id(), Some(SECOND));
        assert!(!select.is_open());
        assert!(!select.is_trigger_focused());
        assert!(press_key(&mut select, Key::ArrowDown).is_empty());
    }

    #[test]
    fn apg_behavior_opens_without_highlighting_and_moves_to_first_enabled_option() {
        let mut select = select().with_apg_behavior();
        select.set_trigger_focused(true);
        for key in [Key::Enter, Key::Space, Key::ArrowDown] {
            press_key(&mut select, key);
            assert!(select.is_open());
            assert_eq!(select.highlighted_id(), None);
            assert_eq!(select.selected_id(), Some(FIRST));
            press_key(&mut select, Key::ArrowDown);
            assert_eq!(select.highlighted_id(), Some(FIRST));
            press_key(&mut select, Key::PageDown);
            assert_eq!(select.highlighted_id(), Some(SECOND));
            press_key(&mut select, Key::PageUp);
            assert_eq!(select.highlighted_id(), Some(FIRST));
            press_key(&mut select, Key::Escape);
            assert!(!select.is_open());
        }
        select.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: false,
                modifiers: Modifiers {
                    alt: true,
                    ..Default::default()
                },
            },
            Timestamp(0),
        );
        assert!(select.is_open());
        assert_eq!(select.highlighted_id(), None);
    }

    #[test]
    fn apg_typeahead_previews_and_option_press_preserves_the_previous_highlight() {
        let mut legacy = select();
        legacy.set_trigger_focused(true);
        press_key(&mut legacy, Key::Character("s".into()));
        assert!(!legacy.is_open());
        assert_eq!(legacy.selected_id(), Some(SECOND));

        let mut select = select().with_apg_behavior();
        select.set_trigger_focused(true);
        press_key(&mut select, Key::Character("s".into()));
        assert!(select.is_open());
        assert_eq!(select.highlighted_id(), Some(SECOND));
        assert_eq!(select.selected_id(), Some(FIRST));
        select.handle_event(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(FIRST),
            },
            Timestamp(0),
        );
        assert!(select.is_option_pressed(FIRST));
        assert_eq!(select.highlighted_id(), Some(SECOND));
        select.handle_event(
            &InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: None,
            },
            Timestamp(0),
        );
        assert!(!select.is_option_pressed(FIRST));
        assert_eq!(select.highlighted_id(), Some(SECOND));
        assert_eq!(select.selected_id(), Some(FIRST));
        press_key(&mut select, Key::Space);
        assert!(!select.is_open());
        assert_eq!(select.selected_id(), Some(SECOND));
    }

    #[test]
    fn loop_navigation_wraps_in_both_directions_and_accepts_repeat() {
        let mut select = select().with_loop_navigation(true);
        select.set_trigger_focused(true);
        press_key(&mut select, Key::Enter);

        press_key(&mut select, Key::ArrowUp);
        assert_eq!(select.highlighted_id(), Some(SECOND));
        let effects = select.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowDown,
                repeat: true,
                modifiers: Modifiers::default(),
            },
            Timestamp(0),
        );
        assert_eq!(effects, [Effect::RequestRedraw]);
        assert_eq!(select.highlighted_id(), Some(FIRST));

        press_key(&mut select, Key::ArrowDown);
        assert_eq!(select.highlighted_id(), Some(SECOND));
        assert_eq!(select.selected_id(), Some(FIRST));
    }

    #[test]
    fn trigger_toggles_only_on_matching_pointer_release() {
        let mut select = select();
        let down = InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(TRIGGER),
        };
        let up = InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(TRIGGER),
        };
        let up_outside = InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(SECOND),
        };

        for expected_open in [true, false] {
            let effects = select.handle_event(&down, Timestamp(0));
            assert_eq!(effects, [Effect::RequestRedraw]);
            assert!(select.is_trigger_pressed());
            assert_ne!(select.is_open(), expected_open);

            select.handle_event(&up_outside, Timestamp(0));
            assert!(!select.is_trigger_pressed());
            assert_ne!(select.is_open(), expected_open);
            assert_eq!(select.selected_id(), Some(FIRST));

            select.handle_event(&down, Timestamp(0));
            let effects = select.handle_event(&up, Timestamp(0));
            assert!(effects.contains(&Effect::OpenChanged {
                target: POPUP,
                open: expected_open,
            }));
            assert!(!select.is_trigger_pressed());
            assert_eq!(select.is_open(), expected_open);
        }

        select.handle_event(&down, Timestamp(0));
        select.handle_event(&InputEvent::WindowFocused(false), Timestamp(0));
        assert!(!select.is_trigger_pressed());
        assert!(select.handle_event(&up, Timestamp(0)).is_empty());
        assert!(!select.is_open());
    }

    #[test]
    fn semantic_open_focuses_trigger_and_pointer_press_can_cancel() {
        let mut select = select();
        let effects = select.handle_event(
            &InputEvent::SemanticAction {
                target: TRIGGER,
                action: SemanticAction::Click,
            },
            Timestamp(0),
        );
        assert!(effects.contains(&Effect::SetFocus(TRIGGER)));
        let effects = select.handle_event(
            &InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(SECOND),
            },
            Timestamp(0),
        );
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::SetFocus(_)))
        );
        assert!(select.is_option_pressed(SECOND));
        select.handle_event(
            &InputEvent::PointerUp {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(POPUP),
            },
            Timestamp(0),
        );
        assert!(!select.is_option_pressed(SECOND));
        assert!(select.is_open());
        assert_eq!(select.selected_id(), Some(FIRST));
    }
}
