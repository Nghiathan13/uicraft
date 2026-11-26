//! Primitive `DatePicker`: Ghép `Calendar` + `Disclosure` + `FocusRecovery` + `PopupPlacement` + `PressBehavior`.
//! Click trigger mở lịch nổi; chọn ngày xong tự đóng lịch & trả focus về nút trigger;
//! `Esc` hoặc click ngoài đóng lịch.
//!
//! Spec: W3C WAI-ARIA APG Date Picker Dialog Pattern + React Aria DatePicker

use uicraft_behaviors::{
    Disclosure, Effect, FocusRecovery, InputEvent, Key, NodeId, PointerButton, PopupOptions,
    PopupPosition, PressBehavior, Rect, Size, compute_popup_position,
};

use crate::{Calendar, CalendarDate, CalendarSelectionMode};

#[derive(Debug, Clone)]
pub struct DatePicker {
    pub(crate) trigger_id: NodeId,
    pub(crate) popup_id: NodeId,
    calendar: Calendar,
    disclosure: Disclosure,
    recovery: FocusRecovery,
    press: PressBehavior,
    trigger_focused: bool,
    popup_options: PopupOptions,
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
            popup_options: PopupOptions::default(),
        }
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

    pub fn selected_date(&self) -> Option<CalendarDate> {
        self.calendar.selected_range().map(|(s, _)| s)
    }

    pub fn formatted_value(&self) -> String {
        match self.selected_date() {
            Some(d) => format!("{:04}-{:02}-{:02}", d.year, d.month, d.day),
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

    fn open(&mut self) -> Vec<Effect> {
        self.recovery.capture(Some(self.trigger_id));
        self.trigger_focused = false;
        self.disclosure.open()
    }

    fn close(&mut self, restore_focus: bool) -> Vec<Effect> {
        let mut effects = self.press.cancel();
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

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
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
                        if CalendarDate::from_node_id(id).is_some() {
                            let mut effects = self.calendar.handle_event(event);
                            effects.extend(self.close(true));
                            effects
                        } else if id == self.popup_id {
                            Vec::new()
                        } else {
                            self.close(false)
                        }
                    } else {
                        self.close(false)
                    }
                } else if self.trigger_focused {
                    self.trigger_focused = false;
                    vec![Effect::ClearFocus, Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::KeyDown { key, repeat, .. } => {
                if self.is_open() {
                    match key {
                        Key::Escape => self.close(true),
                        Key::Enter | Key::Space => {
                            let mut effects = self.calendar.handle_event(event);
                            effects.extend(self.close(true));
                            effects
                        }
                        _ => self.calendar.handle_event(event),
                    }
                } else {
                    match key {
                        Key::Tab if !self.trigger_focused => {
                            self.trigger_focused = true;
                            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
                        }
                        Key::Enter | Key::Space if self.trigger_focused => {
                            self.press.key_down(key, *repeat, Some(self.trigger_id))
                        }
                        _ => Vec::new(),
                    }
                }
            }
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } if !self.is_open() => {
                let mut effects = self.press.key_up(key);
                if effects.contains(&Effect::Activated(self.trigger_id)) {
                    effects.extend(self.open());
                }
                effects
            }
            InputEvent::WindowFocused(false) if self.is_open() => self.close(false),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn date_picker_opens_selects_date_closes_and_restores_focus() {
        let mut dp = DatePicker::new(NodeId(1), NodeId(2), CalendarDate::new(2026, 11, 24));
        assert_eq!(dp.formatted_value(), "2026-11-24");

        // Click trigger -> mở lịch.
        dp.handle_event(&InputEvent::PointerDown {
            position: Default::default(),
            button: PointerButton::Primary,
            target: Some(NodeId(1)),
        });
        assert!(dp.is_open());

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
        assert_eq!(dp.formatted_value(), "2026-11-25");
        assert!(dp.is_trigger_focused());
        assert!(effects.contains(&Effect::SetFocus(NodeId(1))));
    }
}
