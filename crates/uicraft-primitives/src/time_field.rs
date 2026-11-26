//! Primitive `TimeField` (Nhập thời gian chia ô Segment chuẩn Reka UI / React Aria):
//! - Hỗ trợ `HourCycle::H24` (`00:00`..`23:59`) & `HourCycle::H12` (`12:00 AM`..`11:59 PM`), tùy chọn `show_seconds`.
//! - `ArrowLeft`/`ArrowRight` chuyển ô segment (`Hour` → `Minute` → `Second` → `DayPeriod`).
//! - `ArrowUp`/`ArrowDown` tăng/giảm xoay vòng từng segment độc lập; gõ số tự động nhảy sang segment kế tiếp!
//! - Hỗ trợ `SemanticAction::{Increment, Decrement, SetText}` & Auto-Semantics `Role::SpinButton`.
//!
//! Spec: React Aria `TimeField` (Segmented Hour/Minute/Second/AM-PM Input)

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, Rect, Role, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HourCycle {
    H24,
    H12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSegment {
    Hour,
    Minute,
    Second,
    DayPeriod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeValue {
    pub hour: u8,   // 0..=23
    pub minute: u8, // 0..=59
    pub second: u8, // 0..=59
}

impl TimeValue {
    pub const fn new(hour: u8, minute: u8, second: u8) -> Self {
        Self {
            hour: if hour > 23 { 23 } else { hour },
            minute: if minute > 59 { 59 } else { minute },
            second: if second > 59 { 59 } else { second },
        }
    }

    pub const fn total_minutes(self) -> f64 {
        (self.hour as u32 * 60 + self.minute as u32) as f64
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let parts: Vec<&str> = trimmed.split(':').collect();
        if parts.len() < 2 || parts.len() > 3 {
            return None;
        }
        let h: u8 = parts[0].trim().parse().ok()?;
        let m: u8 = parts[1].trim().parse().ok()?;
        let s: u8 = if parts.len() == 3 {
            parts[2].trim().parse().ok()?
        } else {
            0
        };
        if h <= 23 && m <= 59 && s <= 59 {
            Some(Self {
                hour: h,
                minute: m,
                second: s,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimeField {
    id: NodeId,
    value: TimeValue,
    hour_cycle: HourCycle,
    show_seconds: bool,
    active_segment: TimeSegment,
    pending_digit: Option<u8>,
    focused: bool,
    disabled: bool,
    read_only: bool,
}

impl TimeField {
    pub const fn new(id: NodeId, initial: TimeValue) -> Self {
        Self {
            id,
            value: initial,
            hour_cycle: HourCycle::H24,
            show_seconds: false,
            active_segment: TimeSegment::Hour,
            pending_digit: None,
            focused: false,
            disabled: false,
            read_only: false,
        }
    }

    pub const fn with_hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    pub const fn with_seconds(mut self, show_seconds: bool) -> Self {
        self.show_seconds = show_seconds;
        self
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub const fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn value(&self) -> TimeValue {
        self.value
    }

    pub const fn active_segment(&self) -> TimeSegment {
        self.active_segment
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn segments(&self) -> Vec<TimeSegment> {
        let mut s = vec![TimeSegment::Hour, TimeSegment::Minute];
        if self.show_seconds {
            s.push(TimeSegment::Second);
        }
        if self.hour_cycle == HourCycle::H12 {
            s.push(TimeSegment::DayPeriod);
        }
        s
    }

    pub fn formatted(&self) -> String {
        match self.hour_cycle {
            HourCycle::H24 => {
                if self.show_seconds {
                    format!(
                        "{:02}:{:02}:{:02}",
                        self.value.hour, self.value.minute, self.value.second
                    )
                } else {
                    format!("{:02}:{:02}", self.value.hour, self.value.minute)
                }
            }
            HourCycle::H12 => {
                let pm = self.value.hour >= 12;
                let h12 = match self.value.hour % 12 {
                    0 => 12,
                    h => h,
                };
                let period = if pm { "PM" } else { "AM" };
                if self.show_seconds {
                    format!(
                        "{:02}:{:02}:{:02} {period}",
                        h12, self.value.minute, self.value.second
                    )
                } else {
                    format!("{:02}:{:02} {period}", h12, self.value.minute)
                }
            }
        }
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        self.pending_digit = None;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn select_segment(&mut self, segment: TimeSegment) {
        if self.segments().contains(&segment) {
            self.active_segment = segment;
            self.pending_digit = None;
        }
    }

    fn move_segment(&mut self, delta: isize) {
        let segs = self.segments();
        let cur = segs
            .iter()
            .position(|&s| s == self.active_segment)
            .unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, segs.len() as isize - 1) as usize;
        self.active_segment = segs[next];
        self.pending_digit = None;
    }

    fn step_segment(&mut self, delta: i8) -> Vec<Effect> {
        if self.read_only {
            return Vec::new();
        }
        self.pending_digit = None;
        match self.active_segment {
            TimeSegment::Hour => {
                self.value.hour = ((self.value.hour as i16 + delta as i16).rem_euclid(24)) as u8;
            }
            TimeSegment::Minute => {
                self.value.minute =
                    ((self.value.minute as i16 + delta as i16).rem_euclid(60)) as u8;
            }
            TimeSegment::Second => {
                self.value.second =
                    ((self.value.second as i16 + delta as i16).rem_euclid(60)) as u8;
            }
            TimeSegment::DayPeriod => {
                self.value.hour = (self.value.hour + 12) % 24;
            }
        }
        self.emit_value()
    }

    fn type_digit(&mut self, digit: u8) -> Vec<Effect> {
        if self.read_only {
            return Vec::new();
        }
        match self.active_segment {
            TimeSegment::Hour => {
                let (max_h, first_limit) = match self.hour_cycle {
                    HourCycle::H24 => (23u8, 2u8),
                    HourCycle::H12 => (12u8, 1u8),
                };
                if let Some(prev) = self.pending_digit.take() {
                    let combined = prev * 10 + digit;
                    let clamped = combined.min(max_h);
                    self.apply_hour_input(clamped);
                    self.move_segment(1);
                } else if digit > first_limit {
                    self.apply_hour_input(digit.min(max_h));
                    self.move_segment(1);
                } else {
                    self.pending_digit = Some(digit);
                    self.apply_hour_input(digit);
                }
                self.emit_value()
            }
            TimeSegment::Minute => {
                if let Some(prev) = self.pending_digit.take() {
                    self.value.minute = (prev * 10 + digit).min(59);
                    self.move_segment(1);
                } else if digit > 5 {
                    self.value.minute = digit;
                    self.move_segment(1);
                } else {
                    self.pending_digit = Some(digit);
                    self.value.minute = digit;
                }
                self.emit_value()
            }
            TimeSegment::Second => {
                if let Some(prev) = self.pending_digit.take() {
                    self.value.second = (prev * 10 + digit).min(59);
                    self.move_segment(1);
                } else if digit > 5 {
                    self.value.second = digit;
                    self.move_segment(1);
                } else {
                    self.pending_digit = Some(digit);
                    self.value.second = digit;
                }
                self.emit_value()
            }
            TimeSegment::DayPeriod => Vec::new(),
        }
    }

    fn apply_hour_input(&mut self, h: u8) {
        match self.hour_cycle {
            HourCycle::H24 => self.value.hour = h.min(23),
            HourCycle::H12 => {
                let pm = self.value.hour >= 12;
                let norm = h.clamp(1, 12) % 12;
                self.value.hour = if pm { norm + 12 } else { norm };
            }
        }
    }

    fn emit_value(&self) -> Vec<Effect> {
        vec![
            Effect::ValueChanged {
                target: self.id,
                value: self.value.total_minutes(),
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                self.set_focused(*target == Some(self.id))
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => match key {
                Key::ArrowLeft => {
                    self.move_segment(-1);
                    vec![Effect::RequestRedraw]
                }
                Key::ArrowRight => {
                    self.move_segment(1);
                    vec![Effect::RequestRedraw]
                }
                Key::ArrowUp => self.step_segment(1),
                Key::ArrowDown => self.step_segment(-1),
                Key::Home if !self.read_only => {
                    match self.active_segment {
                        TimeSegment::Hour => self.value.hour = 0,
                        TimeSegment::Minute => self.value.minute = 0,
                        TimeSegment::Second => self.value.second = 0,
                        TimeSegment::DayPeriod => self.value.hour %= 12,
                    }
                    self.emit_value()
                }
                Key::End if !self.read_only => {
                    match self.active_segment {
                        TimeSegment::Hour => self.value.hour = 23,
                        TimeSegment::Minute => self.value.minute = 59,
                        TimeSegment::Second => self.value.second = 59,
                        TimeSegment::DayPeriod => {
                            if self.value.hour < 12 {
                                self.value.hour += 12;
                            }
                        }
                    }
                    self.emit_value()
                }
                Key::Character(ch) if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                    if let Some(d) = ch.chars().next().and_then(|c| c.to_digit(10)) {
                        return self.type_digit(d as u8);
                    }
                    if self.active_segment == TimeSegment::DayPeriod && !self.read_only {
                        match ch.to_ascii_lowercase().as_str() {
                            "a" => {
                                self.value.hour %= 12;
                                return self.emit_value();
                            }
                            "p" => {
                                if self.value.hour < 12 {
                                    self.value.hour += 12;
                                }
                                return self.emit_value();
                            }
                            _ => {}
                        }
                    }
                    Vec::new()
                }
                _ => Vec::new(),
            },
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Increment => self.step_segment(1),
                SemanticAction::Decrement => self.step_segment(-1),
                SemanticAction::SetValue(mins) if !self.read_only => {
                    let clamped = mins.round().clamp(0.0, 1439.0) as u32;
                    self.value.hour = (clamped / 60) as u8;
                    self.value.minute = (clamped % 60) as u8;
                    self.emit_value()
                }
                SemanticAction::SetText(txt) if !self.read_only => {
                    if let Some(parsed) = TimeValue::parse(txt) {
                        self.value = parsed;
                        self.emit_value()
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::SpinButton`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::SpinButton, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only)
            .with_numeric(self.value.total_minutes(), 0.0, 1439.0, 1.0)
            .with_value_text(self.formatted())
    }
}
