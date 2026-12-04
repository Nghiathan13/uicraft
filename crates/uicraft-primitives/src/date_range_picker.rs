//! Primitive `DateRangePicker` (Chọn khoảng ngày `start..=end` + Hover/Keyboard Preview chuẩn React Aria / WAI-ARIA APG):
//! - Ghép `Calendar (Range)` + `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! - Click / `Enter` / `Space` ngày 1 đặt mốc bắt đầu, rê chuột hoặc điều hướng phím hiển thị vùng xem trước `preview_range()`,
//!   chọn ngày 2 chốt khoảng và tự đóng lịch + khôi phục focus về nút trigger!
//!
//! Spec: React Aria `DateRangePicker` + W3C WAI-ARIA APG Date Picker Dialog / Grid Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, Role, SemanticAction, SemanticsNode, Size,
    compute_popup_position,
};

use crate::{Calendar, CalendarDate, CalendarLocale, CalendarSelectionMode};

#[derive(Debug, Clone, Copy)]
struct RangeDraft {
    previous_selection: Option<(CalendarDate, CalendarDate)>,
}

#[derive(Debug, Clone)]
pub struct DateRangePicker {
    trigger_id: NodeId,
    popup_id: NodeId,
    calendar: Calendar,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    press: PressBehavior,
    trigger_focused: bool,
    disabled: bool,
    hovered_date: Option<CalendarDate>,
    draft: Option<RangeDraft>,
    close_on_complete: bool,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
    popup_options: PopupOptions,
    prev_month_id: Option<NodeId>,
    next_month_id: Option<NodeId>,
    inner_ids: Vec<NodeId>,
}

impl DateRangePicker {
    pub fn new(trigger_id: NodeId, popup_id: NodeId, initial_month: CalendarDate) -> Self {
        let mut calendar = Calendar::new(initial_month, CalendarSelectionMode::Range);
        calendar.clear_selection();
        Self {
            trigger_id,
            popup_id,
            calendar,
            disclosure: Disclosure::new(popup_id, false),
            recovery: FocusRecovery::new(),
            press: PressBehavior::new(),
            trigger_focused: false,
            disabled: false,
            hovered_date: None,
            draft: None,
            close_on_complete: true,
            min_date: None,
            max_date: None,
            popup_options: PopupOptions::default(),
            prev_month_id: None,
            next_month_id: None,
            inner_ids: Vec::new(),
        }
    }

    pub const fn with_close_on_complete(mut self, close: bool) -> Self {
        self.close_on_complete = close;
        self
    }

    /// Giới hạn ngày nhỏ nhất được phép chọn (React Aria `minValue`).
    pub fn with_min_date(mut self, min: CalendarDate) -> Self {
        self.cancel_draft();
        self.min_date = Some(min);
        self.calendar = self.calendar.with_min_date(min);
        self
    }

    /// Giới hạn ngày lớn nhất được phép chọn (React Aria `maxValue`).
    pub fn with_max_date(mut self, max: CalendarDate) -> Self {
        self.cancel_draft();
        self.max_date = Some(max);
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
        self.cancel_draft();
        self.calendar = self.calendar.with_unavailable_dates(dates);
        self
    }

    pub fn with_range_length(mut self, min: u32, max: Option<u32>) -> Self {
        self.cancel_draft();
        self.calendar = self.calendar.with_range_length(min, max);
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

    pub const fn min_date(&self) -> Option<CalendarDate> {
        self.min_date
    }

    pub const fn max_date(&self) -> Option<CalendarDate> {
        self.max_date
    }

    pub const fn popup_options(&self) -> PopupOptions {
        self.popup_options
    }

    /// Kiểm tra một ngày có nằm trong biên `[min_date, max_date]` hay không.
    pub fn is_date_allowed(&self, date: CalendarDate) -> bool {
        self.min_date.is_none_or(|min| date >= min) && self.max_date.is_none_or(|max| date <= max)
    }

    /// Áp dụng nhanh một khoảng ngày định sẵn (vd "7 ngày gần nhất", "Tháng này").
    /// Tự chuẩn hóa thứ tự `start <= end`, kẹp an toàn vào `[min_date, max_date]` nếu có cấu hình,
    /// và tự đóng popup nếu đang mở kèm `close_on_complete == true`.
    pub fn apply_preset(&mut self, start: CalendarDate, end: CalendarDate) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        if let (Some(min), Some(max)) = (self.min_date, self.max_date)
            && min > max
        {
            return Vec::new();
        }
        let clamp = |mut d: CalendarDate| -> CalendarDate {
            if let Some(min) = self.min_date
                && d < min
            {
                d = min;
            }
            if let Some(max) = self.max_date
                && d > max
            {
                d = max;
            }
            d
        };
        let (raw_s, raw_e) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let (s, e) = (clamp(raw_s), clamp(raw_e));
        let was_open = self.is_open();
        let mut eff = self.calendar.set_selected_range(s, e);
        if !eff
            .iter()
            .any(|effect| matches!(effect, Effect::SelectionChanged(_)))
        {
            return eff;
        }
        self.draft = None;
        self.hovered_date = None;
        if !was_open {
            eff.retain(|effect| !matches!(effect, Effect::SetFocus(_)));
        } else if self.close_on_complete {
            eff.retain(|effect| !matches!(effect, Effect::SetFocus(_)));
            eff.extend(self.close(true));
        }
        eff
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn popup_id(&self) -> NodeId {
        self.popup_id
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

    pub const fn is_selecting_end(&self) -> bool {
        self.draft.is_some()
    }

    pub const fn hovered_date(&self) -> Option<CalendarDate> {
        self.hovered_date
    }

    pub fn calendar(&self) -> &Calendar {
        &self.calendar
    }

    pub fn calendar_mut(&mut self) -> &mut Calendar {
        &mut self.calendar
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

    pub fn selected_range(&self) -> Option<(CalendarDate, CalendarDate)> {
        match self.draft {
            Some(draft) => draft.previous_selection,
            None => self.calendar.selected_range(),
        }
    }

    /// Khoảng xem trước khi đang chọn mốc thứ 2 (theo hover hoặc focus bàn phím).
    pub fn preview_range(&self) -> Option<(CalendarDate, CalendarDate)> {
        if self.is_selecting_end()
            && let Some((start, _)) = self.calendar.selected_range()
        {
            let preview_end = self
                .hovered_date
                .filter(|date| (date.year, date.month) == self.calendar.viewed_month())
                .or_else(|| {
                    (self.calendar.is_grid_focused()
                        && self.is_date_allowed(self.calendar.focused_date()))
                    .then_some(self.calendar.focused_date())
                });
            if let Some(end) = preview_end {
                return Some(if end >= start {
                    (start, end)
                } else {
                    (end, start)
                });
            }
        }
        self.calendar.selected_range()
    }

    pub fn is_in_preview_range(&self, date: CalendarDate) -> bool {
        self.preview_range()
            .is_some_and(|(start, end)| date >= start && date <= end)
    }

    pub fn is_preview_endpoint(&self, date: CalendarDate) -> bool {
        self.preview_range()
            .is_some_and(|(start, end)| date == start || date == end)
    }

    pub fn formatted_value(&self) -> String {
        match self.selected_range() {
            Some((s, e)) => format!(
                "{:04}-{:02}-{:02} → {:04}-{:02}-{:02}",
                s.year, s.month, s.day, e.year, e.month, e.day
            ),
            None => String::new(),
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
                for effect in self.set_trigger_focused(false) {
                    if !eff.contains(&effect) {
                        eff.push(effect);
                    }
                }
            } else {
                for effect in self.press.cancel() {
                    if !eff.contains(&effect) {
                        eff.push(effect);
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

    pub fn open(&mut self) -> Vec<Effect> {
        if self.disabled || self.is_open() {
            return Vec::new();
        }
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        self.hovered_date = None;
        if let Some((start, _)) = self.selected_range() {
            let _ = self.calendar.set_focused_date(start);
        }
        let mut effects = self.press.cancel();
        effects.extend(self.disclosure.open());
        for effect in self.calendar.set_grid_focused(true) {
            if !effects.contains(&effect) {
                effects.push(effect);
            }
        }
        let stop = self.calendar.focus_stop();
        if self.is_date_allowed(self.calendar.focused_date())
            && !effects.contains(&Effect::SetFocus(stop))
        {
            effects.push(Effect::SetFocus(stop));
        }
        effects
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        if !self.is_open() {
            return self.press.cancel();
        }
        let mut effects = self.press.cancel();
        self.cancel_draft();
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

    fn cancel_draft(&mut self) {
        self.hovered_date = None;
        if let Some(draft) = self.draft.take() {
            self.calendar.restore_range(draft.previous_selection);
        }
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

    fn handle_calendar_selection(&mut self, event: &InputEvent) -> Vec<Effect> {
        let previous_selection = self.calendar.selected_range();
        let mut effects = self.calendar.handle_event(event);
        if !effects
            .iter()
            .any(|effect| matches!(effect, Effect::SelectionChanged(_)))
        {
            return effects;
        }
        self.hovered_date = None;
        if self.draft.take().is_none() {
            self.draft = Some(RangeDraft { previous_selection });
            effects.retain(|effect| !matches!(effect, Effect::SelectionChanged(_)));
        } else if self.close_on_complete {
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

        if !self.is_open() {
            return match event {
                InputEvent::PointerDown { button, target, .. }
                    if *button == PointerButton::Primary =>
                {
                    if *target == Some(self.trigger_id) {
                        self.open()
                    } else {
                        self.set_trigger_focused(false)
                    }
                }
                InputEvent::KeyDown {
                    key,
                    repeat,
                    modifiers,
                } if !modifiers.ctrl && !modifiers.meta => {
                    if self.trigger_focused {
                        match key {
                            Key::ArrowDown if !modifiers.shift && !*repeat => self.open(),
                            Key::Enter | Key::Space if !modifiers.alt => {
                                self.press.key_down(key, *repeat, Some(self.trigger_id))
                            }
                            _ => Vec::new(),
                        }
                    } else if *key == Key::Tab && !modifiers.alt {
                        self.set_trigger_focused(true)
                    } else {
                        Vec::new()
                    }
                }
                InputEvent::KeyUp {
                    key: key @ (Key::Enter | Key::Space),
                } => {
                    let mut effects = self.press.key_up(key);
                    if effects.contains(&Effect::Activated(self.trigger_id)) {
                        effects.extend(self.open());
                    }
                    effects
                }
                InputEvent::SemanticAction { target, action } if *target == self.trigger_id => {
                    match action {
                        SemanticAction::Click => self.open(),
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        _ => Vec::new(),
                    }
                }
                InputEvent::WindowFocused(false) => self.press.cancel(),
                _ => Vec::new(),
            };
        }

        if !matches!(event, InputEvent::WindowFocused(false))
            && let Some(effects) = self.calendar.handle_navigation_event(event)
        {
            return effects;
        }

        match event {
            InputEvent::PointerMoved { target, .. } => {
                let next = target
                    .and_then(|id| self.calendar.date_for_node(id))
                    .filter(|&d| self.is_date_allowed(d));
                if next != self.hovered_date {
                    self.hovered_date = next;
                    vec![Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    return self.close(true);
                }
                let Some(id) = *target else {
                    return self.close(false);
                };
                if let Some(date) = self.calendar.date_for_node(id) {
                    if !self.is_date_allowed(date) {
                        return Vec::new();
                    }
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
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } => self.handle_calendar_selection(event),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !(modifiers.ctrl || modifiers.alt || modifiers.meta) => match key {
                Key::Escape => self.close(true),
                Key::Enter | Key::Space
                    if self.trigger_focused && !self.calendar.is_grid_focused() =>
                {
                    self.press.key_down(key, *repeat, Some(self.trigger_id))
                }
                Key::Enter | Key::Space => {
                    if !self.is_date_allowed(self.calendar.focused_date()) {
                        return Vec::new();
                    }
                    self.handle_calendar_selection(event)
                }
                _ => {
                    let had_hover = if matches!(
                        key,
                        Key::ArrowLeft
                            | Key::ArrowRight
                            | Key::ArrowUp
                            | Key::ArrowDown
                            | Key::Home
                            | Key::End
                            | Key::PageUp
                            | Key::PageDown
                    ) {
                        self.hovered_date.take().is_some()
                    } else {
                        false
                    };
                    let mut eff = self.calendar.handle_event(event);
                    if had_hover && !eff.contains(&Effect::RequestRedraw) {
                        eff.push(Effect::RequestRedraw);
                    }
                    eff
                }
            },
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.close(true));
                }
                effects
            }
            InputEvent::SemanticAction { target, action } => {
                if *target == self.trigger_id {
                    match action {
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        SemanticAction::Click => self.close(true),
                        _ => Vec::new(),
                    }
                } else if self.prev_month_id == Some(*target) {
                    if matches!(action, SemanticAction::Click) {
                        self.calendar.prev_month()
                    } else {
                        Vec::new()
                    }
                } else if self.next_month_id == Some(*target) {
                    if matches!(action, SemanticAction::Click) {
                        self.calendar.next_month()
                    } else {
                        Vec::new()
                    }
                } else if let Some(date) = self.calendar.date_for_node(*target) {
                    if !self.is_date_allowed(date) {
                        return Vec::new();
                    }
                    match action {
                        SemanticAction::Focus => {
                            self.trigger_focused = false;
                            self.hovered_date = None;
                            self.calendar.handle_event(event)
                        }
                        SemanticAction::Click => self.handle_calendar_selection(event),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
            }
            InputEvent::WindowFocused(false) => self.close(false),
            _ => Vec::new(),
        }
    }

    pub fn trigger_semantics(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut trig = SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
            .with_bounds(bounds)
            .with_disabled(self.is_disabled())
            .with_expanded(self.is_open());
        let formatted = self.formatted_value();
        if !formatted.is_empty() {
            trig = trig.with_value_text(formatted);
        }
        if self.is_open() {
            trig = trig.with_controls([self.popup_id]);
        }
        trig
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: Trigger `Role::Button` + Popup `Role::Dialog` (khi mở).
    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        popup_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = vec![self.trigger_semantics(trigger_label, trigger_bounds)];
        if self.is_open() {
            nodes.push(
                SemanticsNode::new(self.popup_id, Role::Dialog, "Date Range Calendar")
                    .with_bounds(popup_bounds)
                    .with_modal(false),
            );
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{
        Modifiers, Point, PopupAlign, PopupSide, SemanticsTree, audit_semantics_tree,
    };

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn range_draft_is_not_published_and_escape_preserves_the_previous_value() {
        let start = CalendarDate::new(2026, 11, 10);
        let end = start.add_days(5);
        let draft_start = start.add_days(10);
        let mut picker = DateRangePicker::new(NodeId(1), NodeId(2), start);
        picker.apply_preset(start, end);
        picker.open();
        let effects = picker.handle_event(&InputEvent::SemanticAction {
            target: picker.calendar().day_id(draft_start),
            action: SemanticAction::Click,
        });
        assert!(picker.is_selecting_end());
        assert_eq!(picker.selected_range(), Some((start, end)));
        assert_eq!(picker.preview_range(), Some((draft_start, draft_start)));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::SelectionChanged(_)))
        );
        let escape = picker.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!picker.is_open());
        assert!(escape.contains(&Effect::SetFocus(picker.trigger_id())));
        assert_eq!(picker.calendar().selected_range(), Some((start, end)));
        assert_eq!(picker.selected_range(), Some((start, end)));
    }

    #[test]
    fn rejected_range_can_be_corrected_without_losing_the_draft_start() {
        use crate::CalendarSelectionError;

        let start = CalendarDate::new(2026, 11, 10);
        let unavailable = start.add_days(4);
        let mut picker = DateRangePicker::new(NodeId(1), NodeId(2), start)
            .with_unavailable_dates([unavailable])
            .with_range_length(2, Some(7));
        picker.open();
        for date in [start, unavailable.add_days(1)] {
            picker.handle_event(&InputEvent::SemanticAction {
                target: picker.calendar().day_id(date),
                action: SemanticAction::Click,
            });
        }
        assert!(picker.is_open());
        assert!(picker.is_selecting_end());
        assert_eq!(picker.selected_range(), None);
        assert_eq!(
            picker.calendar().selection_error(),
            Some(CalendarSelectionError::UnavailableDate(unavailable))
        );
        let end = start.add_days(2);
        picker.handle_event(&InputEvent::SemanticAction {
            target: picker.calendar().day_id(end),
            action: SemanticAction::Click,
        });
        assert_eq!(picker.selected_range(), Some((start, end)));
        assert!(!picker.is_open());
    }

    #[test]
    fn date_range_picker_enforces_min_max_bounds_and_applies_presets() {
        let min = CalendarDate::new(2026, 5, 5);
        let max = CalendarDate::new(2026, 5, 20);
        let mut picker = DateRangePicker::new(NodeId(1), NodeId(2), CalendarDate::new(2026, 5, 10))
            .with_min_date(min)
            .with_max_date(max);

        assert_eq!(picker.min_date(), Some(min));
        assert_eq!(picker.max_date(), Some(max));
        assert!(!picker.is_date_allowed(CalendarDate::new(2026, 5, 4)));
        assert!(picker.is_date_allowed(min));
        assert!(picker.is_date_allowed(max));
        assert!(!picker.is_date_allowed(CalendarDate::new(2026, 5, 21)));
        assert!(
            picker
                .calendar()
                .is_date_disabled(CalendarDate::new(2026, 5, 4))
        );
        assert!(
            picker
                .calendar()
                .is_date_disabled(CalendarDate::new(2026, 5, 21))
        );
        assert!(!picker.calendar().can_prev_month());
        assert!(!picker.calendar().can_next_month());

        let open_eff = picker.open();
        assert!(open_eff.contains(&Effect::SetFocus(picker.calendar().focus_stop())));
        // Click ngày ngoài biên (< min) -> bị chặn, không chọn!
        let blocked = picker.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(picker.calendar().day_id(CalendarDate::new(2026, 5, 2))),
        });
        assert!(blocked.is_empty());
        assert_eq!(picker.selected_range(), None);

        // Áp dụng preset vượt biên (2026-05-01 .. 2026-05-25) -> kẹp gọn vào [min, max] và tự đóng popup!
        let eff = picker.apply_preset(
            CalendarDate::new(2026, 5, 25),
            CalendarDate::new(2026, 5, 1),
        );
        assert_eq!(picker.selected_range(), Some((min, max)));
        assert!(!picker.is_open());
        assert!(eff.iter().any(|e| matches!(e, Effect::SelectionChanged(_))));
        assert!(eff.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn two_step_pointer_and_keyboard_selection_with_live_preview() {
        let initial = CalendarDate::new(2026, 11, 10);
        let mut picker = DateRangePicker::new(NodeId(1), NodeId(2), initial)
            .with_today(CalendarDate::new(2026, 11, 25))
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20));
        assert_eq!(
            picker.calendar().today(),
            Some(CalendarDate::new(2026, 11, 25))
        );

        // Open emits SetFocus(calendar.focus_stop())
        let open_eff = picker.open();
        assert!(picker.is_open());
        assert!(picker.calendar().is_grid_focused());
        assert!(open_eff.contains(&Effect::SetFocus(picker.calendar().day_id(initial))));

        // Step 1 via keyboard Enter on Nov 10 -> selecting_end = true, popup stays open
        let s1 = picker.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert!(picker.is_open());
        assert!(picker.is_selecting_end());
        assert!(!s1.iter().any(|e| matches!(e, Effect::SelectionChanged(_))));
        assert_eq!(picker.selected_range(), None);
        assert_eq!(picker.preview_range(), Some((initial, initial)));

        // Keyboard navigation while selecting_end updates live keyboard preview_range()
        picker.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        picker.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        let nov12 = CalendarDate::new(2026, 11, 12);
        assert_eq!(picker.hovered_date(), None);
        assert_eq!(picker.preview_range(), Some((initial, nov12)));
        assert!(picker.is_in_preview_range(CalendarDate::new(2026, 11, 11)));
        assert!(picker.is_preview_endpoint(initial));
        assert!(picker.is_preview_endpoint(nov12));
        assert!(!picker.is_preview_endpoint(CalendarDate::new(2026, 11, 11)));

        // Step 2 via Space completes range, closes popup & restores focus to trigger
        let s2 = picker.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(!picker.is_open());
        assert!(!picker.is_selecting_end());
        assert!(!picker.calendar().is_grid_focused());
        assert!(picker.is_trigger_focused());
        assert_eq!(picker.selected_range(), Some((initial, nov12)));
        assert_eq!(picker.formatted_value(), "2026-11-10 → 2026-11-12");
        assert!(s2.contains(&Effect::SetFocus(NodeId(1))));

        // Re-open with Alt+ArrowDown -> syncs calendar focus to range start (Nov 10)
        let alt_down = Modifiers {
            alt: true,
            ..Default::default()
        };
        let alt_eff = picker.handle_event(&key_down(Key::ArrowDown, alt_down));
        assert!(picker.is_open());
        assert_eq!(picker.calendar().focused_date(), initial);
        assert!(alt_eff.contains(&Effect::SetFocus(picker.calendar().day_id(initial))));

        // Step 1 via pointer on Nov 18 -> Step 2 hover backwards to Nov 14 normalizes preview
        let nov18 = CalendarDate::new(2026, 11, 18);
        let nov14 = CalendarDate::new(2026, 11, 14);
        picker.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(picker.calendar().day_id(nov18)),
        });
        assert!(!picker.is_selecting_end());
        picker.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(picker.calendar().day_id(nov18)),
        });
        assert!(picker.is_open());
        assert!(picker.is_selecting_end());

        let hov_eff = picker.handle_event(&InputEvent::PointerMoved {
            position: Point::default(),
            target: Some(picker.calendar().day_id(nov14)),
        });
        assert!(hov_eff.contains(&Effect::RequestRedraw));
        assert_eq!(picker.hovered_date(), Some(nov14));
        assert_eq!(picker.preview_range(), Some((nov14, nov18)));

        picker.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(picker.calendar().day_id(nov14)),
        });
        assert!(picker.is_open());
        let pick2 = picker.handle_event(&InputEvent::PointerUp {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(picker.calendar().day_id(nov14)),
        });
        assert!(!picker.is_open());
        assert!(!picker.is_selecting_end());
        assert_eq!(picker.selected_range(), Some((nov14, nov18)));
        assert_eq!(picker.formatted_value(), "2026-11-14 → 2026-11-18");
        assert!(pick2.contains(&Effect::SetFocus(NodeId(1))));
    }

    #[test]
    fn month_nav_inner_ids_escape_outside_click_disabled_and_window_blur() {
        let initial = CalendarDate::new(2026, 11, 25);
        let prev_id = NodeId(10);
        let next_id = NodeId(11);
        let heading_id = NodeId(12);
        let mut picker = DateRangePicker::new(NodeId(1), NodeId(2), initial)
            .with_min_date(CalendarDate::new(2026, 11, 5))
            .with_max_date(CalendarDate::new(2026, 12, 20))
            .with_month_nav_ids(prev_id, next_id)
            .with_inner_ids([heading_id])
            .with_popup_options(
                PopupOptions::default()
                    .with_side(PopupSide::Top)
                    .with_align(PopupAlign::End),
            );
        assert_eq!(picker.popup_options().preferred_side, PopupSide::Top);
        assert!(picker.contains(NodeId(1)));
        assert!(picker.contains(NodeId(2)));
        assert!(picker.contains(prev_id));
        assert!(picker.contains(next_id));
        assert!(picker.contains(heading_id));
        assert!(picker.contains(picker.calendar().day_id(initial)));
        assert!(!picker.contains(NodeId(999)));

        // Focus trigger & guard modifier chords
        picker.handle_event(&InputEvent::SemanticAction {
            target: NodeId(1),
            action: SemanticAction::Focus,
        });
        assert!(picker.is_trigger_focused());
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
            for key in [Key::Enter, Key::Space] {
                assert!(picker.handle_event(&key_down(key, modifiers)).is_empty());
                assert!(!picker.is_trigger_pressed());
                assert!(!picker.is_open());
            }
        }
        assert!(
            picker
                .handle_event(&key_down(
                    Key::ArrowDown,
                    Modifiers {
                        ctrl: true,
                        ..Default::default()
                    },
                ))
                .is_empty()
        );
        assert!(!picker.is_open());

        // WindowFocused(false) cancels in-progress Space press
        picker.handle_event(&key_down(Key::Space, Modifiers::default()));
        assert!(picker.is_trigger_pressed());
        picker.handle_event(&InputEvent::WindowFocused(false));
        assert!(!picker.is_trigger_pressed());
        assert!(!picker.is_open());

        // Space KeyDown + KeyUp opens popup
        picker.handle_event(&key_down(Key::Space, Modifiers::default()));
        let up_eff = picker.handle_event(&InputEvent::KeyUp { key: Key::Space });
        assert!(picker.is_open());
        assert!(up_eff.contains(&Effect::SetFocus(picker.calendar().day_id(initial))));

        // Inner chrome & popup surface keep popup open
        assert!(
            picker
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(NodeId(2)),
                })
                .is_empty()
        );
        assert!(
            picker
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(heading_id),
                })
                .is_empty()
        );
        assert!(picker.is_open());

        // Disabled date blocked
        assert!(
            picker
                .handle_event(&InputEvent::PointerDown {
                    position: Point::default(),
                    button: PointerButton::Primary,
                    target: Some(picker.calendar().day_id(CalendarDate::new(2026, 11, 2))),
                })
                .is_empty()
        );
        assert!(picker.is_open());

        // Next month via PointerDown & Prev month via SemanticAction::Click stay open
        picker.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(next_id),
        });
        assert!(picker.is_open());
        assert_eq!(picker.calendar().viewed_month(), (2026, 12));

        picker.handle_event(&InputEvent::SemanticAction {
            target: prev_id,
            action: SemanticAction::Click,
        });
        assert!(picker.is_open());
        assert_eq!(picker.calendar().viewed_month(), (2026, 11));

        // SemanticAction two-step range selection
        let nov10 = CalendarDate::new(2026, 11, 10);
        let nov15 = CalendarDate::new(2026, 11, 15);
        picker.handle_event(&InputEvent::SemanticAction {
            target: picker.calendar().day_id(nov10),
            action: SemanticAction::Click,
        });
        assert!(picker.is_open());
        assert!(picker.is_selecting_end());
        let sem_done = picker.handle_event(&InputEvent::SemanticAction {
            target: picker.calendar().day_id(nov15),
            action: SemanticAction::Click,
        });
        assert!(!picker.is_open());
        assert!(!picker.is_selecting_end());
        assert_eq!(picker.selected_range(), Some((nov10, nov15)));
        assert!(sem_done.contains(&Effect::SetFocus(NodeId(1))));

        // Escape restores focus
        picker.open();
        let esc_eff = picker.handle_event(&key_down(Key::Escape, Modifiers::default()));
        assert!(!picker.is_open());
        assert!(picker.is_trigger_focused());
        assert!(esc_eff.contains(&Effect::SetFocus(NodeId(1))));

        // Outside click closes without stealing focus
        picker.open();
        let out_eff = picker.handle_event(&InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(999)),
        });
        assert!(!picker.is_open());
        assert!(!picker.is_trigger_focused());
        assert!(!picker.calendar().is_grid_focused());
        assert!(!out_eff.contains(&Effect::SetFocus(NodeId(1))));
        assert!(out_eff.contains(&Effect::ClearFocus));

        // WindowFocused(false) closes open popup without stealing focus
        picker.open();
        let blur_eff = picker.handle_event(&InputEvent::WindowFocused(false));
        assert!(!picker.is_open());
        assert!(!picker.calendar().is_grid_focused());
        assert!(!blur_eff.contains(&Effect::SetFocus(NodeId(1))));

        // Disabling closes open popup, clears focus, and blocks events
        picker.open();
        let dis_eff = picker.set_disabled(true);
        assert!(picker.is_disabled());
        assert!(!picker.is_open());
        assert!(dis_eff.contains(&Effect::ClearFocus));
        assert!(picker.open().is_empty());
        assert!(picker.set_trigger_focused(true).is_empty());
        assert!(
            picker
                .handle_event(&InputEvent::SemanticAction {
                    target: NodeId(1),
                    action: SemanticAction::Click,
                })
                .is_empty()
        );
    }

    #[test]
    fn trigger_semantics_and_semantics_nodes_pass_aria_audit() {
        let root_id = NodeId(1);
        let trig_id = NodeId(10);
        let pop_id = NodeId(11);
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: 220.0,
            height: 32.0,
        };

        let mut picker = DateRangePicker::new(trig_id, pop_id, CalendarDate::new(2026, 11, 25));

        // Unselected closed state
        let empty_trig = picker.trigger_semantics("Sprint window", bounds);
        assert_eq!(empty_trig.role, Role::Button);
        assert_eq!(empty_trig.expanded, Some(false));
        assert!(!empty_trig.disabled);
        assert!(empty_trig.controls.is_empty());
        assert_eq!(empty_trig.value_text, None);

        // Selected closed state
        picker.apply_preset(
            CalendarDate::new(2026, 11, 10),
            CalendarDate::new(2026, 11, 18),
        );
        let mut closed_tree = SemanticsTree::new(root_id);
        closed_tree.push(
            SemanticsNode::new(root_id, Role::Window, "App")
                .with_bounds(bounds)
                .with_children([trig_id]),
        );
        for node in picker.semantics_nodes("Sprint window", bounds, bounds) {
            closed_tree.push(node);
        }
        assert!(audit_semantics_tree(&closed_tree).is_empty());
        assert_eq!(
            closed_tree.find(trig_id).unwrap().value_text.as_deref(),
            Some("2026-11-10 → 2026-11-18")
        );

        // Disabled state
        picker.set_disabled(true);
        assert!(picker.trigger_semantics("Sprint window", bounds).disabled);
        let _ = picker.set_disabled(false);

        // Open state
        picker.open();
        let open_trig = picker.trigger_semantics("Sprint window", bounds);
        assert_eq!(open_trig.expanded, Some(true));
        assert_eq!(open_trig.controls, [pop_id]);

        let mut open_tree = SemanticsTree::new(root_id);
        open_tree.push(
            SemanticsNode::new(root_id, Role::Window, "App")
                .with_bounds(bounds)
                .with_children([trig_id, pop_id]),
        );
        for node in picker.semantics_nodes("Sprint window", bounds, bounds) {
            open_tree.push(node);
        }
        let violations = audit_semantics_tree(&open_tree);
        assert!(violations.is_empty(), "ARIA violations: {violations:?}");
        let dialog = open_tree.find(pop_id).unwrap();
        assert_eq!(dialog.role, Role::Dialog);
        assert!(!dialog.modal);
    }
}
