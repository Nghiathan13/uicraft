//! Primitive `Select` chuẩn **WAI-ARIA APG Select-Only Combobox**:
//! - Giữ giá trị đang chọn (`selected_value()`, `selected_id()`).
//! - **Hỗ trợ Typeahead ngay cả khi đóng** (gõ ký tự khi focus vào trigger sẽ nhảy thẳng tới mục khớp,
//!   y hệt `<select>` bản địa trên macOS/Windows/Linux!).
//! - Khi đóng: `ArrowDown`/`ArrowUp`/`Enter`/`Space` mở danh sách và highlight mục đang chọn.
//! - Khi mở: `ArrowDown`/`ArrowUp`/`Home`/`End` duyệt mục, `Enter`/`Space` chốt chọn & phục hồi focus
//!   về trigger, `Escape` đóng giữ nguyên giá trị cũ.
//! - Xuất đầy đủ `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::ComboBox` + `controls` + `active_descendant`
//!   + `Role::Listbox` + `Role::ListboxOption` với `pos_in_set`/`set_size` 1-based).
//!
//! Spec: W3C WAI-ARIA APG Select-Only Combobox Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, FocusItem, FocusRecovery, InputEvent, Key, NodeId, Orientation,
    PointerButton, PopupOptions, PopupPosition, PressBehavior, Rect, Role, RovingFocus,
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
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, popup_size, viewport, self.popup_options)
    }

    fn is_option_enabled(&self, id: NodeId) -> bool {
        self.options.iter().any(|o| o.id == id && !o.disabled)
    }

    fn open(&mut self, focus_id: Option<NodeId>) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        let mut eff = self.disclosure.open();
        let target = focus_id
            .or_else(|| self.selected_id())
            .or_else(|| self.options.iter().find(|o| !o.disabled).map(|o| o.id));
        if let Some(id) = target {
            eff.extend(self.highlight.set_focused(Some(id)));
        }
        eff
    }

    fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return Vec::new();
        }
        let mut eff = self.disclosure.close();
        eff.extend(self.typeahead.reset());
        if restore_focus {
            self.trigger_focused = true;
            eff.extend(self.recovery.restore());
        } else {
            self.recovery.clear();
        }
        eff
    }

    fn commit_selection(&mut self, id: NodeId) -> Vec<Effect> {
        if !self.is_option_enabled(id) {
            return Vec::new();
        }
        let mut eff = self.selection.select(id);
        let _ = self.highlight.set_focused(Some(id));
        eff.extend(self.close(true));
        eff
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
                    self.trigger_focused = true;
                    let mut eff = vec![Effect::SetFocus(self.trigger_id)];
                    if self.is_open() {
                        eff.extend(self.close(true));
                    } else {
                        eff.extend(self.open(None));
                    }
                    eff
                } else if let Some(id) = *target
                    && self.is_open()
                    && self.is_option_enabled(id)
                {
                    let mut eff = self.highlight.set_focused(Some(id));
                    eff.extend(self.press.pointer_down(*button, Some(id)));
                    eff
                } else if self.is_open() {
                    self.trigger_focused = false;
                    self.close(false)
                } else {
                    self.trigger_focused = false;
                    Vec::new()
                }
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut eff = self.press.pointer_up(*button, *target);
                if let Some(id) = *target
                    && eff.contains(&Effect::Activated(id))
                    && self.is_open()
                {
                    eff.extend(self.commit_selection(id));
                }
                eff
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } => {
                if !self.is_open() && !self.trigger_focused {
                    return Vec::new();
                }

                if !self.is_open() {
                    match key {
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
                        // Typeahead ngay cả khi Select đang đóng -> chọn thẳng mục khớp!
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
                            if let Some(id) = m.matched {
                                eff.extend(self.selection.select(id));
                                let _ = self.highlight.set_focused(Some(id));
                            }
                            eff
                        }
                        _ => Vec::new(),
                    }
                } else {
                    match key {
                        Key::Escape => self.close(true),
                        Key::Tab => self.close(false),
                        Key::Enter | Key::Space if !*repeat => {
                            if let Some(id) = self.highlight.focused() {
                                self.commit_selection(id)
                            } else {
                                self.close(true)
                            }
                        }
                        Key::ArrowUp if modifiers.alt => {
                            if let Some(id) = self.highlight.focused() {
                                self.commit_selection(id)
                            } else {
                                self.close(true)
                            }
                        }
                        Key::ArrowDown | Key::ArrowUp | Key::Home | Key::End => {
                            self.highlight.handle_key_down(key)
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
                                eff.extend(self.highlight.set_focused(Some(id)));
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
                        SemanticAction::Focus => {
                            self.trigger_focused = true;
                            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
                        }
                        SemanticAction::Click => {
                            self.trigger_focused = true;
                            if self.is_open() {
                                self.close(true)
                            } else {
                                self.open(None)
                            }
                        }
                        _ => Vec::new(),
                    }
                } else if self.is_option_enabled(*target) && matches!(action, SemanticAction::Click)
                {
                    self.commit_selection(*target)
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut eff = self.press.cancel();
                eff.extend(self.close(false));
                eff
            }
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
        let mut trigger = SemanticsNode::new(self.trigger_id, Role::ComboBox, label)
            .with_bounds(trigger_bounds)
            .with_disabled(self.disabled)
            .with_expanded(self.is_open());
        if let Some(opt) = self.selected_option() {
            trigger = trigger.with_value_text(opt.label.as_ref());
        }
        if !self.is_open() {
            return vec![trigger];
        }

        trigger = trigger.with_controls([self.listbox_id]);
        if let Some(active) = self.highlighted_id() {
            trigger = trigger.with_active_descendant(active);
        }

        let mut nodes = Vec::with_capacity(self.options.len() + 2);
        nodes.push(trigger);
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
