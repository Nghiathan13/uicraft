//! Primitive `DateRangePicker` (Chọn khoảng ngày `start..=end` + Hover Preview chuẩn Reka UI / React Aria):
//! - Ghép `Calendar (Range)` + `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! - Click ngày 1 đặt mốc bắt đầu, rê chuột hiển thị vùng xem trước `preview_range()`, click ngày 2 chốt khoảng
//!   và tự đóng lịch + khôi phục focus về nút trigger!
//!
//! Spec: React Aria `DateRangePicker` + WAI-ARIA APG Grid Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, Role, SemanticAction, SemanticsNode, Size,
    compute_popup_position,
};

use crate::{Calendar, CalendarDate, CalendarSelectionMode};

#[derive(Debug, Clone)]
pub struct DateRangePicker {
    trigger_id: NodeId,
    popup_id: NodeId,
    calendar: Calendar,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    press: PressBehavior,
    trigger_focused: bool,
    hovered_date: Option<CalendarDate>,
    selecting_end: bool,
    close_on_complete: bool,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
    popup_options: PopupOptions,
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
            hovered_date: None,
            selecting_end: false,
            close_on_complete: true,
            min_date: None,
            max_date: None,
            popup_options: PopupOptions::default(),
        }
    }

    pub const fn with_close_on_complete(mut self, close: bool) -> Self {
        self.close_on_complete = close;
        self
    }

    /// Giới hạn ngày nhỏ nhất được phép chọn (React Aria `minValue`).
    pub const fn with_min_date(mut self, min: CalendarDate) -> Self {
        self.min_date = Some(min);
        self
    }

    /// Giới hạn ngày lớn nhất được phép chọn (React Aria `maxValue`).
    pub const fn with_max_date(mut self, max: CalendarDate) -> Self {
        self.max_date = Some(max);
        self
    }

    pub const fn min_date(&self) -> Option<CalendarDate> {
        self.min_date
    }

    pub const fn max_date(&self) -> Option<CalendarDate> {
        self.max_date
    }

    /// Kiểm tra một ngày có nằm trong biên `[min_date, max_date]` hay không.
    pub fn is_date_allowed(&self, date: CalendarDate) -> bool {
        self.min_date.is_none_or(|min| date >= min) && self.max_date.is_none_or(|max| date <= max)
    }

    /// Áp dụng nhanh một khoảng ngày định sẵn (vd "7 ngày gần nhất", "Tháng này").
    /// Tự chuẩn hóa thứ tự `start <= end`, kẹp an toàn vào `[min_date, max_date]` nếu có cấu hình,
    /// và tự đóng popup nếu đang mở kèm `close_on_complete == true`.
    pub fn apply_preset(&mut self, start: CalendarDate, end: CalendarDate) -> Vec<Effect> {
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
        self.selecting_end = false;
        self.hovered_date = None;
        let mut eff = self.calendar.set_selected_range(s, e);
        if self.is_open() && self.close_on_complete {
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

    pub fn is_trigger_focused(&self) -> bool {
        !self.is_open() && self.trigger_focused
    }

    pub fn calendar(&self) -> &Calendar {
        &self.calendar
    }

    pub fn selected_range(&self) -> Option<(CalendarDate, CalendarDate)> {
        self.calendar.selected_range()
    }

    /// Khoảng xem trước khi đang chọn mốc thứ 2 và rê chuột qua ngày khác.
    pub fn preview_range(&self) -> Option<(CalendarDate, CalendarDate)> {
        if self.selecting_end
            && let Some((start, _)) = self.calendar.selected_range()
            && let Some(hov) = self.hovered_date
        {
            return Some(if hov >= start {
                (start, hov)
            } else {
                (hov, start)
            });
        }
        self.calendar.selected_range()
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

    pub fn open(&mut self) -> Vec<Effect> {
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        self.hovered_date = None;
        self.disclosure.open()
    }

    pub fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        let mut effects = self.press.cancel();
        self.hovered_date = None;
        self.selecting_end = false;
        effects.extend(self.disclosure.close());
        if restore_focus {
            self.trigger_focused = true;
            effects.extend(self.recovery.restore());
        } else {
            self.recovery.clear();
        }
        effects
    }

    pub fn set_trigger_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.trigger_focused == focused {
            return Vec::new();
        }
        self.trigger_focused = focused;
        if focused {
            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if !self.is_open() {
            return match event {
                InputEvent::PointerDown { button, target, .. }
                    if *button == PointerButton::Primary =>
                {
                    if *target == Some(self.trigger_id) {
                        self.trigger_focused = true;
                        self.open()
                    } else {
                        self.set_trigger_focused(false)
                    }
                }
                InputEvent::KeyDown { key, repeat, .. } if self.trigger_focused => {
                    if matches!(key, Key::Enter | Key::Space | Key::ArrowDown) && !*repeat {
                        self.open()
                    } else {
                        Vec::new()
                    }
                }
                InputEvent::SemanticAction { target, action } if *target == self.trigger_id => {
                    match action {
                        SemanticAction::Click => self.open(),
                        SemanticAction::Focus => self.set_trigger_focused(true),
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
        }

        match event {
            InputEvent::PointerMoved { target, .. } => {
                let next = target
                    .and_then(CalendarDate::from_node_id)
                    .filter(|&d| self.is_date_allowed(d));
                if next != self.hovered_date {
                    self.hovered_date = next;
                    vec![Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown {
                key: Key::Escape, ..
            } => self.close(true),
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if *target == Some(self.trigger_id) {
                    return self.close(true);
                }
                if let Some(date) = target.and_then(CalendarDate::from_node_id) {
                    if !self.is_date_allowed(date) {
                        return Vec::new();
                    }
                } else if *target != Some(self.popup_id) {
                    return self.close(false);
                }
                let mut eff = self.calendar.handle_event(event);
                let selected_now = eff.iter().any(|e| matches!(e, Effect::SelectionChanged(_)));
                if selected_now {
                    if !self.selecting_end {
                        self.selecting_end = true;
                    } else {
                        self.selecting_end = false;
                        if self.close_on_complete {
                            eff.extend(self.close(true));
                        }
                    }
                }
                eff
            }
            InputEvent::KeyDown {
                key: Key::Enter | Key::Space,
                ..
            } if !self.is_date_allowed(self.calendar.focused_date()) => Vec::new(),
            _ => {
                let mut eff = self.calendar.handle_event(event);
                if eff.iter().any(|e| matches!(e, Effect::SelectionChanged(_))) {
                    if !self.selecting_end {
                        self.selecting_end = true;
                    } else {
                        self.selecting_end = false;
                        if self.close_on_complete {
                            eff.extend(self.close(true));
                        }
                    }
                }
                eff
            }
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2: Trigger `Role::Button` + Popup `Role::Dialog` (khi mở).
    pub fn semantics_nodes(
        &self,
        trigger_label: impl Into<Cow<'static, str>>,
        trigger_bounds: Rect,
        popup_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = vec![
            SemanticsNode::new(self.trigger_id, Role::Button, trigger_label)
                .with_bounds(trigger_bounds)
                .with_expanded(self.is_open())
                .with_value_text(self.formatted_value()),
        ];
        if self.is_open() {
            nodes.push(
                SemanticsNode::new(self.popup_id, Role::Dialog, "Date Range Calendar")
                    .with_bounds(popup_bounds),
            );
        }
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        picker.open();
        // Click ngày ngoài biên (< min) -> bị chặn, không chọn!
        let blocked = picker.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(CalendarDate::new(2026, 5, 2).to_node_id()),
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
    }
}
