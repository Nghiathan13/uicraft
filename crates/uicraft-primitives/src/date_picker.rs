//! Primitive `DatePicker`: Ghép `Calendar` + `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! Click trigger mở lịch nổi; chọn ngày xong tự đóng lịch & trả focus về nút trigger;
//! `Esc` hoặc click ngoài đóng lịch.
//!
//! Spec: W3C WAI-ARIA APG Date Picker Dialog Pattern + React Aria DatePicker

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, SemanticAction, Size, compute_popup_position,
};

use crate::{Calendar, CalendarDate, CalendarLocale, CalendarSelectionMode};

#[derive(Debug, Clone)]
pub struct DatePicker {
    pub(crate) trigger_id: NodeId,
    pub(crate) popup_id: NodeId,
    calendar: Calendar,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    press: PressBehavior,
    trigger_focused: bool,
    disabled: bool,
    popup_options: PopupOptions,
    prev_month_id: Option<NodeId>,
    next_month_id: Option<NodeId>,
    inner_ids: Vec<NodeId>,
}

impl DatePicker {
    pub fn new(trigger_id: NodeId, popup_id: NodeId, initial_date: CalendarDate) -> Self {
        Self {
            trigger_id,
            popup_id,
            calendar: Calendar::new(initial_date, CalendarSelectionMode::Single),
            disclosure: Disclosure::new(popup_id, false),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
            trigger_focused: false,
            disabled: false,
            popup_options: PopupOptions::default(),
            prev_month_id: None,
            next_month_id: None,
            inner_ids: Vec::new(),
        }
    }

    pub fn with_min_date(mut self, min: CalendarDate) -> Self {
        self.calendar = self.calendar.with_min_date(min);
        self
    }

    pub fn with_max_date(mut self, max: CalendarDate) -> Self {
        self.calendar = self.calendar.with_max_date(max);
        self
    }

    pub fn with_today(mut self, today: CalendarDate) -> Self {
        self.calendar = self.calendar.with_today(today);
        self
    }

    pub fn with_locale(mut self, locale: CalendarLocale) -> Self {
        self.calendar = self.calendar.with_locale(locale);
        self
    }

    pub fn with_unavailable_dates(mut self, dates: impl IntoIterator<Item = CalendarDate>) -> Self {
        self.calendar = self.calendar.with_unavailable_dates(dates);
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        let _ = self.set_disabled(disabled);
        self
    }

    pub const fn with_popup_options(mut self, options: PopupOptions) -> Self {
        self.popup_options = options;
        self
    }

    pub const fn with_month_nav_ids(mut self, prev_id: NodeId, next_id: NodeId) -> Self {
        self.prev_month_id = Some(prev_id);
        self.next_month_id = Some(next_id);
        self
    }

    pub fn with_inner_ids(mut self, ids: impl IntoIterator<Item = NodeId>) -> Self {
        self.inner_ids = ids.into_iter().collect();
        self
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn popup_id(&self) -> NodeId {
        self.popup_id
    }

    pub const fn popup_options(&self) -> PopupOptions {
        self.popup_options
    }

    pub fn is_open(&self) -> bool {
        self.disclosure.is_open()
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn is_trigger_focused(&self) -> bool {
        !self.is_open() && self.trigger_focused
    }

    pub fn is_trigger_pressed(&self) -> bool {
        self.press.is_pressed(self.trigger_id)
    }

    pub fn calendar(&self) -> &Calendar {
        &self.calendar
    }

    pub fn calendar_mut(&mut self) -> &mut Calendar {
        &mut self.calendar
    }

    pub fn selected_date(&self) -> Option<CalendarDate> {
        self.calendar.selected_range().map(|(s, _)| s)
    }

    pub fn formatted_value(&self) -> String {
        match self.selected_date() {
            Some(d) => format!("{:04}-{:02}-{:02}", d.year, d.month, d.day),
            None => String::new(),
        }
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id == self.trigger_id
            || id == self.popup_id
            || self.prev_month_id == Some(id)
            || self.next_month_id == Some(id)
            || self.inner_ids.contains(&id)
            || self.calendar.contains_date_id(id)
            || self.calendar.navigation_part(id).is_some()
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            let mut eff = if self.is_open() {
                self.close(false)
            } else {
                Vec::new()
            };
            if self.trigger_focused {
                for e in self.set_trigger_focused(false) {
                    if !eff.contains(&e) {
                        eff.push(e);
                    }
                }
            } else {
                for e in self.press.cancel() {
                    if !eff.contains(&e) {
                        eff.push(e);
                    }
                }
            }
            eff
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
        if focused {
            if self.is_open() && self.calendar.is_grid_focused() {
                let _ = self.calendar.set_grid_focused(false);
            }
            if self.trigger_focused {
                return Vec::new();
            }
            self.trigger_focused = true;
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else {
            if !self.trigger_focused {
                return self.press.cancel();
            }
            self.trigger_focused = false;
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    pub fn compute_popup_rect(
        &self,
        trigger_rect: Rect,
        popup_size: Size,
        viewport: Size,
    ) -> PopupPosition {
        compute_popup_position(trigger_rect, popup_size, viewport, self.popup_options)
    }

    pub fn open_popup(&mut self) -> Vec<Effect> {
        self.open()
    }

    pub fn close_popup(&mut self, restore_focus: bool) -> Vec<Effect> {
        self.close(restore_focus)
    }

    fn open(&mut self) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        if let Some(selected) = self.selected_date() {
            let _ = self.calendar.set_focused_date(selected);
        }
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.open());
        let grid_effects = self.calendar.set_grid_focused(true);
        for effect in grid_effects {
            if !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        let stop = self.calendar.focus_stop();
        if !self.calendar.is_date_disabled(self.calendar.focused_date())
            && !effects.contains(&Effect::SetFocus(stop))
        {
            effects.push(Effect::SetFocus(stop));
        }
        effects
    }

    fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return self.press.cancel();
        }
        let mut effects = self.press.cancel();
        self.calendar.clear_selection_error();
        let navigation_focused = self.calendar.navigation_focused().is_some();
        self.calendar.reset_navigation();
        let grid_clear = self.calendar.set_grid_focused(false);
        effects.extend(self.disclosure.close());
        if restore_focus {
            self.trigger_focused = true;
            for effect in self.recovery.restore() {
                if !effects.contains(&effect) {
                    effects.push(effect);
                }
            }
        } else {
            let was_trigger_focused = self.trigger_focused;
            self.trigger_focused = false;
            self.recovery.clear();
            for effect in grid_clear {
                if !effects.contains(&effect) {
                    effects.push(effect);
                }
            }
            if (was_trigger_focused || navigation_focused) && !effects.contains(&Effect::ClearFocus)
            {
                effects.push(Effect::ClearFocus);
            }
        }
        effects
    }

    fn select_with_calendar(&mut self, event: &InputEvent) -> Vec<Effect> {
        let mut effects = self.calendar.handle_event(event);
        if effects
            .iter()
            .any(|effect| matches!(effect, Effect::SelectionChanged(_)))
        {
            effects.extend(self.close(true));
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return match event {
                InputEvent::WindowFocused(false) => self.press.cancel(),
                _ => Vec::new(),
            };
        }

        if self.is_open()
            && !matches!(event, InputEvent::WindowFocused(false))
            && let Some(effects) = self.calendar.handle_navigation_event(event)
        {
            return effects;
        }

        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    if self.is_open() {
                        self.close(true)
                    } else {
                        self.open()
                    }
                } else if self.is_open() {
                    if let Some(id) = *target {
                        if self.calendar.contains_date_id(id) {
                            self.calendar.handle_event(event)
                        } else if self.prev_month_id == Some(id) {
                            self.calendar.prev_month()
                        } else if self.next_month_id == Some(id) {
                            self.calendar.next_month()
                        } else if id == self.popup_id || self.inner_ids.contains(&id) {
                            Vec::new()
                        } else {
                            self.close(false)
                        }
                    } else {
                        self.close(false)
                    }
                } else if self.trigger_focused {
                    self.set_trigger_focused(false)
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } if self.is_open() => self.select_with_calendar(event),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !(modifiers.ctrl || modifiers.alt || modifiers.meta) => {
                if self.is_open() {
                    match key {
                        Key::Escape => self.close(true),
                        Key::Enter | Key::Space
                            if self.trigger_focused && !self.calendar.is_grid_focused() =>
                        {
                            self.press.key_down(key, *repeat, Some(self.trigger_id))
                        }
                        Key::Enter | Key::Space => self.select_with_calendar(event),
                        _ => self.calendar.handle_event(event),
                    }
                } else {
                    match key {
                        Key::Tab if !self.trigger_focused => self.set_trigger_focused(true),
                        Key::Enter | Key::Space if self.trigger_focused => {
                            self.press.key_down(key, *repeat, Some(self.trigger_id))
                        }
                        _ => Vec::new(),
                    }
                }
            }
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    if self.is_open() {
                        effects.extend(self.close(true));
                    } else {
                        effects.extend(self.open());
                    }
                }
                effects
            }
            InputEvent::SemanticAction { target, action } => {
                if *target == self.trigger_id {
                    match action {
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        SemanticAction::Click => {
                            if self.is_open() {
                                self.close(true)
                            } else {
                                self.open()
                            }
                        }
                        _ => Vec::new(),
                    }
                } else if self.is_open() && self.prev_month_id == Some(*target) {
                    if matches!(action, SemanticAction::Click) {
                        self.calendar.prev_month()
                    } else {
                        Vec::new()
                    }
                } else if self.is_open() && self.next_month_id == Some(*target) {
                    if matches!(action, SemanticAction::Click) {
                        self.calendar.next_month()
                    } else {
                        Vec::new()
                    }
                } else if self.is_open()
                    && let Some(date) = self.calendar.date_for_node(*target)
                {
                    if self.calendar.is_date_disabled(date) {
                        Vec::new()
                    } else {
                        match action {
                            SemanticAction::Focus => {
                                self.trigger_focused = false;
                                self.calendar.handle_event(event)
                            }
                            SemanticAction::Click => self.select_with_calendar(event),
                            _ => Vec::new(),
                        }
                    }
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                if self.is_open() {
                    effects.extend(self.close(false));
                }
                effects
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Point, PopupAlign, PopupSide, Role, SemanticsNode, SemanticsTree,
        audit_semantics_tree,
    };

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn date_picker_opens_selects_date_closes_and_restores_focus() {
        let mut dp = DatePicker::new(NodeId(1), NodeId(2), CalendarDate::new(2026, 11, 24));
        assert_eq!(dp.formatted_value(), "2026-11-24");

        // Click trigger -> mở lịch.
        let open_eff = dp.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(dp.is_open());
        assert!(dp.calendar().is_grid_focused());
        assert!(open_eff.contains(&Effect::SetFocus(dp.calendar().focus_stop())));

        // ArrowRight (sang 25/11) -> Enter -> chọn 2026-11-25, đóng lịch và trả focus về trigger!
        dp.handle_event(&InputEvent::KeyDown {
            key: Key::ArrowRight,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        let effects = dp.handle_event(&InputEvent::KeyDown {
            key: Key::Enter,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(!dp.is_open());
        assert!(!dp.calendar().is_grid_focused());
        assert_eq!(dp.formatted_value(), "2026-11-25");
        assert!(dp.is_trigger_focused());
        assert!(effects.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn open_emits_calendar_focus_stop_and_escape_restores_focus_without_changing_selection() {
        let initial = CalendarDate::new(2026, 11, 25);
        let mut dp = DatePicker::new(NodeId(1), NodeId(2), initial)
            .with_today(initial)
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20));

        assert_eq!(dp.trigger_id(), NodeId(1));
        assert_eq!(dp.popup_id(), NodeId(2));
        assert_eq!(dp.calendar().today(), Some(initial));

        let open_eff = dp.open_popup();
        assert!(dp.is_open());
        assert!(open_eff.contains(&Effect::SetFocus(dp.calendar().day_id(initial))));
        assert!(open_eff.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: true,
        }));

        // Navigate across month with PageDown -> Escape must keep initial selection and restore trigger focus.
        dp.handle_event(&key_down(Key::PageDown, Modifiers::default()));
        assert_eq!(dp.calendar().viewed_month(), (2026, 12));
        let esc_eff = dp.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!dp.is_open());
        assert!(!dp.calendar().is_grid_focused());
        assert_eq!(dp.selected_date(), Some(initial));
        assert_eq!(dp.formatted_value(), "2026-11-25");
        assert!(dp.is_trigger_focused());
        assert!(esc_eff.contains(&Effect::SetFocus(NodeId(1))));

        // Re-opening syncs calendar back to selected date (2026-11-25).
        let reopen_eff = dp.open_popup();
        assert_eq!(dp.calendar().viewed_month(), (2026, 11));
        assert_eq!(dp.calendar().focused_date(), initial);
        assert!(reopen_eff.contains(&Effect::SetFocus(dp.calendar().day_id(initial))));
    }

    #[test]
    fn month_nav_disabled_date_inner_chrome_keep_open_and_outside_click_closes_without_stealing() {
        let initial = CalendarDate::new(2026, 11, 25);
        let prev_id = NodeId(10);
        let next_id = NodeId(11);
        let heading_id = NodeId(12);
        let mut dp = DatePicker::new(NodeId(1), NodeId(2), initial)
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20))
            .with_month_nav_ids(prev_id, next_id)
            .with_inner_ids([heading_id]);

        assert!(dp.contains(NodeId(1)));
        assert!(dp.contains(NodeId(2)));
        assert!(dp.contains(prev_id));
        assert!(dp.contains(next_id));
        assert!(dp.contains(heading_id));
        assert!(dp.contains(dp.calendar().day_id(initial)));
        assert!(!dp.contains(NodeId(999)));

        dp.open_popup();
        assert!(dp.is_open());

        // Clicking popup surface or inner chrome keeps popup open.
        assert!(
            dp.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            })
            .is_empty()
        );
        assert!(
            dp.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(heading_id),
            })
            .is_empty()
        );
        assert!(dp.is_open());

        // Clicking disabled date (Nov 1) keeps popup open & does not change selection.
        assert!(
            dp.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(dp.calendar().day_id(CalendarDate::new(2026, 11, 1))),
            })
            .is_empty()
        );
        assert!(dp.is_open());
        assert_eq!(dp.selected_date(), Some(initial));

        // Clicking next month button switches month while keeping popup open.
        dp.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(next_id),
        });
        assert!(dp.is_open());
        assert_eq!(dp.calendar().viewed_month(), (2026, 12));

        // Clicking disabled Dec 25 keeps popup open.
        assert!(
            dp.handle_event(&InputEvent::PointerDown {
                position: Point::default(),
                button: PointerButton::Primary,
                target: Some(dp.calendar().day_id(CalendarDate::new(2026, 12, 25))),
            })
            .is_empty()
        );
        assert!(dp.is_open());

        // Clicking prev month button returns to November while keeping popup open.
        dp.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(prev_id),
        });
        assert!(dp.is_open());
        assert_eq!(dp.calendar().viewed_month(), (2026, 11));

        // Clicking outside closes popup without SetFocus(trigger_id).
        let outside_eff = dp.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(!dp.is_open());
        assert!(!dp.is_trigger_focused());
        assert!(!dp.calendar().is_grid_focused());
        assert!(!outside_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(outside_eff.contains(&Effect::ClearFocus));
        assert!(outside_eff.contains(&Effect::OpenChanged {
            target: NodeId(2),
            open: false,
        }));
    }

    #[test]
    fn modifier_chords_disabled_state_semantic_actions_and_window_blur() {
        let initial = CalendarDate::new(2026, 11, 25);
        let prev_id = NodeId(10);
        let next_id = NodeId(11);
        let mut dp = DatePicker::new(NodeId(1), NodeId(2), initial)
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20))
            .with_month_nav_ids(prev_id, next_id)
            .with_popup_options(
                PopupOptions::default()
                    .with_side(PopupSide::Top)
                    .with_align(PopupAlign::End),
            );
        assert_eq!(dp.popup_options().preferred_side, PopupSide::Top);

        // Focus trigger via SemanticAction::Focus and guard modifier chords on Enter/Space.
        let focus_eff = dp.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Focus,
        });
        assert!(focus_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(dp.is_trigger_focused());

        for modifiers in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            for key in [Key::Enter, Key::Space, Key::Tab] {
                assert!(dp.handle_event(&key_down(key, modifiers)).is_empty());
                assert!(!dp.is_trigger_pressed());
                assert!(!dp.is_open());
            }
        }

        // WindowFocused(false) cancels in-progress trigger press.
        dp.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(dp.is_trigger_pressed());
        dp.handle_event(&InputEvent::WindowFocused(false));
        assert!(!dp.is_trigger_pressed());
        assert!(!dp.is_open());

        // Space press + KeyUp opens popup.
        dp.handle_event(&key_down(Key::Space, Modifiers::default()));
        let up_eff = dp.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(dp.is_open());
        assert!(up_eff.contains(&Effect::SetFocus(dp.calendar().day_id(initial))));

        // Modifier chords while open (e.g. Ctrl+Escape, Ctrl+ArrowRight) are ignored.
        assert!(
            dp.handle_event(&key_down(
                Key::Escape,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ))
            .is_empty()
        );
        assert!(dp.is_open());
        assert!(
            dp.handle_event(&key_down(
                Key::ArrowRight,
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ))
            .is_empty()
        );
        assert_eq!(dp.calendar().focused_date(), initial);

        // Shift+Tab when open does not hijack focus or close on its own.
        assert!(
            dp.handle_event(&key_down(
                Key::Tab,
                Modifiers {
                    shift: true,
                    ..Default::default()
                },
            ))
            .is_empty()
        );
        assert!(dp.is_open());

        // SemanticAction::Click on next_id switches month keeping open; on enabled date selects & closes.
        dp.handle_event(&InputEvent::SemanticAction {
            target: next_id,
            action: SemanticAction::Click,
        });
        assert!(dp.is_open());
        assert_eq!(dp.calendar().viewed_month(), (2026, 12));

        let dec10 = CalendarDate::new(2026, 12, 10);
        dp.handle_event(&InputEvent::SemanticAction {
            target: dp.calendar().day_id(dec10),
            action: SemanticAction::Focus,
        });
        assert_eq!(dp.calendar().focused_date(), dec10);
        let pick_eff = dp.handle_event(&InputEvent::SemanticAction {
            target: dp.calendar().day_id(dec10),
            action: SemanticAction::Click,
        });
        assert!(!dp.is_open());
        assert_eq!(dp.selected_date(), Some(dec10));
        assert!(pick_eff.contains(&Effect::SetFocus(NodeId(1))));

        // SemanticAction::Click on trigger toggles open -> closed.
        dp.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(dp.is_open());
        dp.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Click,
        });
        assert!(!dp.is_open());

        // WindowFocused(false) closes open popup without stealing focus.
        dp.open_popup();
        assert!(dp.is_open());
        let blur_eff = dp.handle_event(&InputEvent::WindowFocused(false));
        assert!(!dp.is_open());
        assert!(!dp.calendar().is_grid_focused());
        assert!(!blur_eff.contains(&Effect::SetFocus(NodeId(1))));

        // Disabling blocks opening & focusing, and set_disabled(true) closes open & blurs focused.
        dp.open_popup();
        assert!(dp.is_open());
        let dis_eff = dp.set_disabled(true);
        assert!(dp.is_disabled());
        assert!(!dp.is_open());
        assert!(!dp.calendar().is_grid_focused());
        assert!(dis_eff.contains(&Effect::ClearFocus));
        assert!(dp.open_popup().is_empty());
        assert!(dp.set_trigger_focused(true).is_empty());
        assert!(
            dp.handle_event(&InputEvent::SemanticAction {
                target: NodeId(1),
                action: SemanticAction::Click,
            })
            .is_empty()
        );
        assert!(!dp.is_open());

        let _ = dp.set_disabled(false);
        let _ = dp.set_trigger_focused(true);
        dp.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(dp.is_trigger_pressed());
        let dis_blur = dp.set_disabled(true);
        assert!(!dp.is_trigger_focused());
        assert!(!dp.is_trigger_pressed());
        assert!(dis_blur.contains(&Effect::ClearFocus));
    }

    #[test]
    fn trigger_semantics_and_semantics_nodes_pass_aria_audit_closed_and_open() {
        let root_id = NodeId(1);
        let trig_id = NodeId(10);
        let pop_id = NodeId(11);
        let grid_id = NodeId(12);
        let b = |_| Rect {
            x: 0.0,
            y: 0.0,
            width: 160.0,
            height: 32.0,
        };

        let mut dp = DatePicker::new(trig_id, pop_id, CalendarDate::new(2026, 11, 25));

        // Closed state.
        let closed_trig = dp.trigger_semantics("Release date", b(trig_id));
        assert_eq!(closed_trig.role, Role::ComboBox);
        assert_eq!(closed_trig.expanded, Some(false));
        assert!(!closed_trig.disabled);
        assert_eq!(closed_trig.value_text.as_deref(), Some("2026-11-25"));
        assert!(closed_trig.controls.is_empty());

        let mut closed_tree = SemanticsTree::new(root_id);
        closed_tree.push(
            SemanticsNode::new(root_id, Role::Window, "App")
                .with_bounds(b(root_id))
                .with_children([trig_id]),
        );
        for node in dp.semantics_nodes("Release date", grid_id, b) {
            closed_tree.push(node);
        }
        assert!(audit_semantics_tree(&closed_tree).is_empty());

        // Disabled state.
        dp.set_disabled(true);
        let disabled_trig = dp.trigger_semantics("Release date", b(trig_id));
        assert!(disabled_trig.disabled);
        let _ = dp.set_disabled(false);

        // Open state.
        dp.open_popup();
        let open_trig = dp.trigger_semantics("Release date", b(trig_id));
        assert_eq!(open_trig.expanded, Some(true));
        assert_eq!(open_trig.controls, [pop_id]);

        let mut open_tree =
            SemanticsTree::new(root_id).with_focus(Some(dp.calendar().focus_stop()));
        open_tree.push(
            SemanticsNode::new(root_id, Role::Window, "App")
                .with_bounds(b(root_id))
                .with_children([trig_id, pop_id]),
        );
        for node in dp.semantics_nodes("Release date", grid_id, b) {
            open_tree.push(node);
        }
        let violations = audit_semantics_tree(&open_tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
    }
}
