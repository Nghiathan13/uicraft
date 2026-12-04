//! Segmented time input with 12- and 24-hour clocks and shared range validation.
//!
//! Spec: W3C WAI-ARIA APG Spinbutton Pattern + React Aria TimeField

use std::borrow::Cow;

use uicraft_behaviors::{
    CaretBlink, Effect, InputEvent, InvalidState, Key, Modifiers, NodeId, PointerButton, Rect,
    Role, SemanticAction, SemanticsNode, TextBuffer, TimerId, Timestamp,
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

impl TimeSegment {
    const ALL: [Self; 4] = [Self::Hour, Self::Minute, Self::Second, Self::DayPeriod];

    const fn index(self) -> usize {
        match self {
            Self::Hour => 0,
            Self::Minute => 1,
            Self::Second => 2,
            Self::DayPeriod => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Hour => "Hour",
            Self::Minute => "Minute",
            Self::Second => "Second",
            Self::DayPeriod => "Day period",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeValue {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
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

    /// Parse a whole time in 24-hour notation or with an explicit AM/PM suffix.
    pub fn parse(raw: &str) -> Option<Self> {
        let normalized = normalize_time_input(raw);
        let trimmed = normalized.trim();
        let suffix = trimmed
            .len()
            .checked_sub(2)
            .and_then(|at| trimmed.split_at_checked(at));
        let (clock, period) = match suffix {
            Some((clock, suffix)) if suffix.eq_ignore_ascii_case("am") => (clock, Some(0)),
            Some((clock, suffix)) if suffix.eq_ignore_ascii_case("pm") => (clock, Some(12)),
            _ => (trimmed, None),
        };
        let mut parts = clock.split(':');
        let mut hour: u8 = parts.next()?.trim().parse().ok()?;
        let minute: u8 = parts.next()?.trim().parse().ok()?;
        let second: u8 = if let Some(seconds) = parts.next() {
            seconds.trim().parse().ok()?
        } else {
            0
        };
        if parts.next().is_some() || minute > 59 || second > 59 {
            return None;
        }
        if let Some(offset) = period {
            if !(1..=12).contains(&hour) {
                return None;
            }
            hour = (hour % 12) + offset;
        } else if hour > 23 {
            return None;
        }
        Some(Self {
            hour,
            minute,
            second,
        })
    }
}

#[derive(Debug, Clone)]
pub struct TimeField {
    id: NodeId,
    value: TimeValue,
    hour_cycle: HourCycle,
    show_seconds: bool,
    active_segment: TimeSegment,
    draft: Option<TextBuffer>,
    // Let the const builders discard a draft without having to drop the buffer in const code.
    editing: bool,
    error: Option<(TimeSegment, EntryError)>,
    focused: bool,
    caret: CaretBlink,
    disabled: bool,
    read_only: bool,
}

#[derive(Debug, Clone, Copy)]
enum EntryError {
    Segment,
    Time,
}

impl TimeField {
    pub const fn new(id: NodeId, initial: TimeValue) -> Self {
        Self {
            id,
            value: TimeValue::new(initial.hour, initial.minute, initial.second),
            hour_cycle: HourCycle::H24,
            show_seconds: false,
            active_segment: TimeSegment::Hour,
            draft: None,
            editing: false,
            error: None,
            focused: false,
            caret: CaretBlink::new(),
            disabled: false,
            read_only: false,
        }
    }

    pub const fn with_hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        if !self.has_segment(self.active_segment) {
            self.active_segment = TimeSegment::Hour;
        }
        self.reset_entry();
        self.error = None;
        self
    }

    pub const fn with_seconds(mut self, show_seconds: bool) -> Self {
        self.show_seconds = show_seconds;
        if !self.has_segment(self.active_segment) {
            self.active_segment = TimeSegment::Minute;
        }
        self.reset_entry();
        self.error = None;
        self
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        if disabled {
            self.focused = false;
            self.reset_entry();
            self.error = None;
        }
        self
    }

    pub const fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        if read_only {
            self.reset_entry();
            self.error = None;
        }
        self
    }

    pub fn with_blink_timer(mut self, timer: TimerId, interval_ms: u64) -> Self {
        self.caret = self.caret.with_timer(timer, interval_ms);
        self
    }

    pub fn is_caret_visible(&self) -> bool {
        self.focused && self.editing && self.caret.is_visible()
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn value(&self) -> TimeValue {
        self.value
    }

    pub const fn hour_cycle(&self) -> HourCycle {
        self.hour_cycle
    }

    pub const fn shows_seconds(&self) -> bool {
        self.show_seconds
    }

    pub const fn active_segment(&self) -> TimeSegment {
        self.active_segment
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            self.reset_entry();
            self.set_focused(false)
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if disabled {
            self.reset_entry();
            self.error = None;
        }
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_read_only(&mut self, read_only: bool) -> Vec<Effect> {
        if self.read_only == read_only {
            return Vec::new();
        }
        self.read_only = read_only;
        self.reset_entry();
        self.error = None;
        vec![Effect::RequestRedraw]
    }

    pub const fn has_segment(&self, segment: TimeSegment) -> bool {
        match segment {
            TimeSegment::Hour | TimeSegment::Minute => true,
            TimeSegment::Second => self.show_seconds,
            TimeSegment::DayPeriod => matches!(self.hour_cycle, HourCycle::H12),
        }
    }

    pub fn segments(&self) -> Vec<TimeSegment> {
        self.visible_segments().collect()
    }

    fn visible_segments(&self) -> impl Iterator<Item = TimeSegment> + '_ {
        TimeSegment::ALL
            .into_iter()
            .filter(|&segment| self.has_segment(segment))
    }

    /// IDs are ordered Hour, Minute, Second, DayPeriod. Hidden segments do not participate.
    pub fn segment_node_id(&self, ids: [NodeId; 4], segment: TimeSegment) -> Option<NodeId> {
        self.has_segment(segment).then_some(ids[segment.index()])
    }

    pub fn active_segment_id(&self, ids: [NodeId; 4]) -> NodeId {
        ids[self.active_segment.index()]
    }

    pub fn segment_for_id(&self, ids: [NodeId; 4], target: NodeId) -> Option<TimeSegment> {
        self.visible_segments()
            .find(|&segment| ids[segment.index()] == target)
    }

    fn numeric(&self, segment: TimeSegment) -> (u8, u8, u8) {
        match segment {
            TimeSegment::Hour if self.hour_cycle == HourCycle::H12 => {
                let hour = (self.value.hour + 11) % 12 + 1;
                (hour, 1, 12)
            }
            TimeSegment::Hour => (self.value.hour, 0, 23),
            TimeSegment::Minute => (self.value.minute, 0, 59),
            TimeSegment::Second => (self.value.second, 0, 59),
            TimeSegment::DayPeriod => (u8::from(self.value.hour >= 12), 0, 1),
        }
    }

    pub fn segment_text(&self, segment: TimeSegment) -> String {
        let (value, _, _) = self.numeric(segment);
        if segment == TimeSegment::DayPeriod {
            if value == 0 { "AM".into() } else { "PM".into() }
        } else {
            format!("{value:02}")
        }
    }

    pub fn formatted(&self) -> String {
        let mut text = format!(
            "{}:{:02}",
            self.segment_text(TimeSegment::Hour),
            self.value.minute
        );
        if self.show_seconds {
            text.push_str(&format!(":{:02}", self.value.second));
        }
        if self.hour_cycle == HourCycle::H12 {
            text.push(' ');
            text.push_str(if self.value.hour >= 12 { "PM" } else { "AM" });
        }
        text
    }

    /// The current editable text, before it is committed as a time value.
    pub fn segment_editor(&self, segment: TimeSegment) -> Option<&TextBuffer> {
        self.draft
            .as_ref()
            .filter(|_| self.editing && segment == self.active_segment)
    }

    pub fn error_segment(&self) -> Option<TimeSegment> {
        self.error.map(|(segment, _)| segment)
    }

    pub fn error_message(&self) -> Option<String> {
        let (segment, error) = self.error?;
        Some(match error {
            EntryError::Time => "Enter a valid time.".into(),
            EntryError::Segment if segment == TimeSegment::DayPeriod => "Enter AM or PM.".into(),
            EntryError::Segment => {
                let (_, min, max) = self.numeric(segment);
                format!("{} must be {min}–{max}.", segment.label())
            }
        })
    }

    const fn reset_entry(&mut self) {
        self.editing = false;
    }

    fn edit(&mut self) -> &mut TextBuffer {
        if !self.editing {
            self.draft = Some(TextBuffer::new(
                self.id,
                self.segment_text(self.active_segment),
                false,
            ));
            self.editing = true;
        }
        self.draft
            .as_mut()
            .expect("an active time entry has a buffer")
    }

    fn finish_edit(&mut self) -> Vec<Effect> {
        let effects = self.submit_edit(false);
        self.reset_entry();
        effects
    }

    fn reject(&mut self, segment: TimeSegment, error: EntryError) -> Vec<Effect> {
        self.error = Some((segment, error));
        vec![Effect::RequestRedraw]
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        let mut effects = if focused {
            Vec::new()
        } else {
            let mut effects = self.finish_edit();
            self.caret.stop(&mut effects);
            effects
        };
        self.focused = focused;
        let focus = if focused {
            Effect::SetFocus(self.id)
        } else {
            Effect::ClearFocus
        };
        effects.push(focus);
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn select_segment(&mut self, segment: TimeSegment) {
        if self.has_segment(segment) {
            self.active_segment = segment;
            self.reset_entry();
        }
    }

    /// Set the actual focus target of a mounted segment; None blurs the field.
    pub fn set_segment_focused(&mut self, ids: [NodeId; 4], target: Option<NodeId>) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let Some(target) = target else {
            return self.set_focused(false);
        };
        let Some(segment) = self.segment_for_id(ids, target) else {
            return Vec::new();
        };
        if self.focused && self.active_segment == segment {
            return Vec::new();
        }
        let was_editing = self.editing;
        let mut effects = self.finish_edit();
        if was_editing {
            self.caret.stop(&mut effects);
        }
        self.select_segment(segment);
        self.focused = true;
        effects.push(Effect::SetFocus(target));
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn move_segment(&mut self, delta: isize) -> bool {
        let visible = self.segments();
        let current = visible
            .iter()
            .position(|&segment| segment == self.active_segment)
            .unwrap_or(0);
        let index = current.saturating_add_signed(delta).min(visible.len() - 1);
        self.select_segment(visible[index]);
        current != index
    }

    fn assign_segment(&mut self, segment: TimeSegment, value: u8) {
        match segment {
            TimeSegment::Hour if self.hour_cycle == HourCycle::H12 => {
                let offset = if self.value.hour >= 12 { 12 } else { 0 };
                self.value.hour = (value % 12) + offset;
            }
            TimeSegment::Hour => self.value.hour = value,
            TimeSegment::Minute => self.value.minute = value,
            TimeSegment::Second => self.value.second = value,
            TimeSegment::DayPeriod => self.value.hour = (self.value.hour % 12) + 12 * value,
        }
    }

    fn change_segment(&mut self, segment: TimeSegment, value: u8) -> Vec<Effect> {
        let previous = self.value;
        self.assign_segment(segment, value);
        self.accept_segment(previous, segment)
    }

    fn accept_segment(&mut self, previous: TimeValue, segment: TimeSegment) -> Vec<Effect> {
        let redraw = self.editing || self.error_segment() == Some(segment);
        self.reset_entry();
        if self.error_segment() == Some(segment) {
            self.error = None;
        }
        self.emit_changed(previous, redraw)
    }

    fn step_segment(&mut self, segment: TimeSegment, delta: i16) -> Vec<Effect> {
        if self.read_only {
            return Vec::new();
        }
        let previous = self.value;
        if let Some(current) = self
            .segment_editor(segment)
            .and_then(|draft| self.segment_text_value(segment, draft.text()))
        {
            self.assign_segment(segment, current);
        }
        // Stepping the hour crosses noon and midnight, even when displaying 12-hour time.
        if segment == TimeSegment::Hour {
            self.value.hour = (i16::from(self.value.hour) + delta).rem_euclid(24) as u8;
        } else {
            let (current, _, max) = self.numeric(segment);
            let next = (i16::from(current) + delta).rem_euclid(i16::from(max) + 1) as u8;
            self.assign_segment(segment, next);
        }
        self.accept_segment(previous, segment)
    }

    fn edit_digits(&mut self, text: &str, typing: bool) -> Vec<Effect> {
        let segment = self.active_segment;
        let (_, _, max) = self.numeric(segment);
        let replace = !self.editing || self.error_segment() == Some(segment);
        let draft = self.edit();
        if (replace && draft.selection_range().is_none())
            || draft.text().len() - draft.selected_text().len() + text.len() > 2
        {
            draft.select_all();
        }
        draft.insert_text(text, Timestamp(0));
        let complete = draft.text().len() == 2 || draft.text().as_bytes()[0] - b'0' > max / 10;
        if complete || !typing {
            self.submit_edit(typing)
        } else {
            self.clear_active_error();
            vec![Effect::RequestRedraw]
        }
    }

    fn submit_edit(&mut self, advance: bool) -> Vec<Effect> {
        let segment = self.active_segment;
        let Some(draft) = self.segment_editor(segment) else {
            return Vec::new();
        };
        let Some(value) = self.segment_text_value(segment, draft.text()) else {
            return self.reject(segment, EntryError::Segment);
        };
        let effects = self.change_segment(segment, value);
        if advance {
            self.move_segment(1);
        }
        effects
    }

    fn clear_active_error(&mut self) {
        if self.error_segment() == Some(self.active_segment) {
            self.error = None;
        }
    }

    fn emit_changed(&self, previous: TimeValue, redraw: bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        if previous != self.value {
            effects.push(Effect::ValueChanged {
                target: self.id,
                value: self.value.total_minutes(),
            });
        }
        if !effects.is_empty() || redraw {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn change_time(&mut self, value: TimeValue) -> Vec<Effect> {
        let previous = self.value;
        let redraw = self.editing || self.error.is_some();
        self.reset_entry();
        self.error = None;
        self.value = value;
        self.emit_changed(previous, redraw)
    }

    fn enter_time(&mut self, segment: TimeSegment, text: &str) -> Vec<Effect> {
        match TimeValue::parse(text) {
            Some(value) => self.change_time(value),
            None => self.reject(segment, EntryError::Time),
        }
    }

    fn segment_text_value(&self, segment: TimeSegment, text: &str) -> Option<u8> {
        if segment == TimeSegment::DayPeriod {
            if text.eq_ignore_ascii_case("a") || text.eq_ignore_ascii_case("am") {
                return Some(0);
            }
            if text.eq_ignore_ascii_case("p") || text.eq_ignore_ascii_case("pm") {
                return Some(1);
            }
            return None;
        }
        let number = text.parse().ok()?;
        let (_, min, max) = self.numeric(segment);
        (min..=max).contains(&number).then_some(number)
    }

    fn enter_text(&mut self, segment: TimeSegment, text: &str, typing: bool) -> Vec<Effect> {
        if self.read_only {
            return Vec::new();
        }
        let normalized = normalize_time_input(text);
        let text = normalized.trim();
        if typing && text == ":" && segment != TimeSegment::DayPeriod {
            return self.navigate(1);
        }
        if text.contains(':') {
            return self.enter_time(segment, text);
        }
        if typing
            && segment != TimeSegment::DayPeriod
            && (1..=2).contains(&text.len())
            && text.bytes().all(|digit| digit.is_ascii_digit())
        {
            return self.edit_digits(text, true);
        }
        if let Some(number) = self.segment_text_value(segment, text) {
            return self.change_segment(segment, number);
        }
        if typing && text.chars().count() == 1 && !text.as_bytes()[0].is_ascii_digit() {
            return Vec::new();
        }
        self.reject(segment, EntryError::Segment)
    }

    fn navigate(&mut self, delta: isize) -> Vec<Effect> {
        let mut effects = self.finish_edit();
        if self.move_segment(delta) && !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn move_caret(&mut self, left: bool, extend: bool) -> Vec<Effect> {
        if self.read_only || (!self.editing && !extend) {
            return if extend {
                Vec::new()
            } else {
                self.navigate(if left { -1 } else { 1 })
            };
        }
        let entering = !self.editing;
        let draft = self.edit();
        if entering && !left {
            draft.move_home(false);
        }
        if !extend
            && draft.selection_range().is_none()
            && (left && draft.cursor() == 0 || !left && draft.cursor() == draft.text().len())
        {
            return self.navigate(if left { -1 } else { 1 });
        }
        if left {
            draft.move_left(extend, false)
        } else {
            draft.move_right(extend, false)
        }
    }

    fn delete_text(&mut self, backward: bool) -> Vec<Effect> {
        let entering = !self.editing;
        let draft = self.edit();
        if entering && !backward {
            draft.move_home(false);
        }
        if backward {
            draft.backspace(false, Timestamp(0));
        } else {
            draft.delete(false, Timestamp(0));
        }
        self.clear_active_error();
        vec![Effect::RequestRedraw]
    }

    fn handle_key(&mut self, key: &Key, modifiers: Modifiers) -> Vec<Effect> {
        if (modifiers.ctrl || modifiers.meta)
            && !modifiers.alt
            && let Key::Character(text) = key
        {
            if text.eq_ignore_ascii_case("c") {
                let selection = self
                    .segment_editor(self.active_segment)
                    .map_or_else(Vec::new, TextBuffer::copy);
                return if selection.is_empty() {
                    vec![Effect::CopyToClipboard(self.formatted())]
                } else {
                    selection
                };
            }
            if text.eq_ignore_ascii_case("a") && !self.read_only {
                return self.edit().select_all();
            }
            if text.eq_ignore_ascii_case("x") && !self.read_only && self.editing {
                let mut effects = self.edit().cut(Timestamp(0));
                effects.retain(|effect| !matches!(effect, Effect::TextChanged { .. }));
                if !effects.is_empty() {
                    self.clear_active_error();
                }
                return effects;
            }
        }
        if modifiers.ctrl || modifiers.meta || modifiers.alt {
            return Vec::new();
        }
        let segment = self.active_segment;
        if self
            .segment_editor(segment)
            .is_some_and(TextBuffer::is_composing)
            && *key != Key::Escape
        {
            return Vec::new();
        }
        let large_step = match segment {
            TimeSegment::Hour => 2,
            TimeSegment::Minute | TimeSegment::Second => 5,
            TimeSegment::DayPeriod => 1,
        };
        match key {
            Key::ArrowLeft => self.move_caret(true, modifiers.shift),
            Key::ArrowRight => self.move_caret(false, modifiers.shift),
            Key::ArrowUp => self.step_segment(segment, 1),
            Key::ArrowDown => self.step_segment(segment, -1),
            Key::PageUp => self.step_segment(segment, large_step),
            Key::PageDown => self.step_segment(segment, -large_step),
            Key::Home if modifiers.shift && !self.read_only => self.edit().move_home(true),
            Key::End if modifiers.shift && !self.read_only => {
                let entering = !self.editing;
                let draft = self.edit();
                if entering {
                    draft.move_home(false);
                }
                draft.move_end(true)
            }
            Key::Home if !self.read_only => self.change_segment(segment, self.numeric(segment).1),
            Key::End if !self.read_only => self.change_segment(segment, self.numeric(segment).2),
            Key::Backspace | Key::Delete if !self.read_only => {
                self.delete_text(*key == Key::Backspace)
            }
            Key::Enter if self.editing => self.submit_edit(false),
            Key::Escape if self.editing => {
                self.reset_entry();
                self.clear_active_error();
                vec![Effect::RequestRedraw]
            }
            Key::Character(text) => self.enter_text(segment, text, true),
            _ => Vec::new(),
        }
    }

    fn handle_segment_action(
        &mut self,
        segment: TimeSegment,
        action: &SemanticAction,
    ) -> Vec<Effect> {
        match action {
            SemanticAction::Increment => self.step_segment(segment, 1),
            SemanticAction::Decrement => self.step_segment(segment, -1),
            SemanticAction::SetValue(value) if !self.read_only && value.is_finite() => {
                let (_, min, max) = self.numeric(segment);
                if (f64::from(min)..=f64::from(max)).contains(value) {
                    self.change_segment(segment, value.round() as u8)
                } else {
                    self.reject(segment, EntryError::Segment)
                }
            }
            SemanticAction::SetText(text) => self.enter_text(segment, text, false),
            _ => Vec::new(),
        }
    }

    /// Route segmented interaction by the mounted IDs while retaining the whole-field value event.
    pub fn handle_segment_event(&mut self, ids: [NodeId; 4], event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let before = self.active_segment;
        let mut effects = match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let focus_target = match *target {
                    Some(id) if id == self.id => Some(self.active_segment_id(ids)),
                    Some(id) if self.segment_for_id(ids, id).is_some() => Some(id),
                    _ => None,
                };
                self.set_segment_focused(ids, focus_target)
            }
            InputEvent::SemanticAction { target, action } => {
                match self.segment_for_id(ids, *target) {
                    Some(_) if *action == SemanticAction::Focus => {
                        self.set_segment_focused(ids, Some(*target))
                    }
                    Some(segment) => {
                        let was_editing = self.editing;
                        let mut effects = self.handle_segment_action(segment, action);
                        self.update_draft_caret(was_editing, &mut effects);
                        effects
                    }
                    None => self.handle_event(event),
                }
            }
            _ => self.handle_event(event),
        };
        if self.focused {
            let active = self.active_segment_id(ids);
            for effect in &mut effects {
                if *effect == Effect::SetFocus(self.id) {
                    *effect = Effect::SetFocus(active);
                }
            }
            if before != self.active_segment && !effects.contains(&Effect::SetFocus(active)) {
                effects.push(Effect::SetFocus(active));
            }
        }
        effects
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if matches!(
            event,
            InputEvent::WindowFocused(_) | InputEvent::TimerFired(_)
        ) {
            let mut effects = self.caret.handle_event(event, self.focused && self.editing);
            if matches!(event, InputEvent::WindowFocused(false))
                && self
                    .segment_editor(self.active_segment)
                    .is_some_and(TextBuffer::is_composing)
            {
                effects.extend(self.edit().set_preedit(String::new()));
            }
            return effects;
        }
        if self.disabled {
            return Vec::new();
        }

        if let InputEvent::PointerDown {
            button: PointerButton::Primary,
            target,
            ..
        } = event
        {
            return self.set_focused(*target == Some(self.id));
        }

        let was_editing = self.editing;
        let mut effects = self.handle_edit_event(event);
        self.update_draft_caret(was_editing, &mut effects);
        effects
    }

    fn update_draft_caret(&mut self, was_editing: bool, effects: &mut Vec<Effect>) {
        if self.focused && self.editing {
            if !effects.is_empty() {
                self.caret.restart(effects);
            }
        } else if was_editing {
            self.caret.stop(effects);
        }
    }

    fn handle_edit_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => {
                self.handle_key(key, *modifiers)
            }
            InputEvent::ClipboardPaste(text) if self.focused && !self.read_only => {
                let normalized = normalize_time_input(text);
                let text = normalized.trim();
                if self.editing
                    && self.active_segment != TimeSegment::DayPeriod
                    && (1..=2).contains(&text.len())
                    && text.bytes().all(|digit| digit.is_ascii_digit())
                {
                    return self.edit_digits(text, false);
                }
                self.enter_text(self.active_segment, text, false)
            }
            InputEvent::ImePreedit { text } if self.focused && !self.read_only => {
                if !self.editing {
                    if text.is_empty() {
                        return Vec::new();
                    }
                    self.edit().select_all();
                }
                self.edit().set_preedit(text.clone())
            }
            InputEvent::ImeCommit(text) if self.focused && !self.read_only => {
                let mut effects = if self.editing {
                    self.edit().set_preedit(String::new())
                } else {
                    Vec::new()
                };
                if !text.is_empty() {
                    effects.extend(self.enter_text(self.active_segment, text, true));
                }
                effects
            }
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Increment => self.step_segment(self.active_segment, 1),
                SemanticAction::Decrement => self.step_segment(self.active_segment, -1),
                SemanticAction::SetValue(minutes) if !self.read_only && minutes.is_finite() => {
                    if !(0.0..=1439.0).contains(minutes) {
                        return self.reject(self.active_segment, EntryError::Time);
                    }
                    let minutes = minutes.round() as u32;
                    self.change_time(TimeValue::new(
                        (minutes / 60) as u8,
                        (minutes % 60) as u8,
                        self.value.second,
                    ))
                }
                SemanticAction::SetText(text) if !self.read_only => {
                    self.enter_time(self.active_segment, text)
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    pub fn group_semantics(
        &self,
        ids: [NodeId; 4],
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Group, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_children(self.visible_segments().map(|segment| ids[segment.index()]))
    }

    pub fn segment_semantics(
        &self,
        id: NodeId,
        segment: TimeSegment,
        bounds: Rect,
    ) -> SemanticsNode {
        let (value, min, max) = self.numeric(segment);
        let mut node = SemanticsNode::new(id, Role::SpinButton, segment.label())
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only)
            .with_numeric(f64::from(value), f64::from(min), f64::from(max), 1.0);
        if segment == TimeSegment::DayPeriod {
            node = node.with_value_text(self.segment_text(segment));
        }
        if self.error_segment() == Some(segment) {
            node = node.with_invalid(InvalidState::True);
        }
        node
    }

    /// The legacy single-control semantics report the whole time in minutes.
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(self.id, Role::SpinButton, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only)
            .with_numeric(self.value.total_minutes(), 0.0, 1439.0, 1.0)
            .with_value_text(self.formatted());
        if self.error.is_some() {
            node = node.with_invalid(InvalidState::True);
        }
        node
    }
}

fn normalize_time_input(raw: &str) -> Cow<'_, str> {
    if !raw
        .chars()
        .any(|ch| ('\u{FF01}'..='\u{FF5E}').contains(&ch))
    {
        return Cow::Borrowed(raw);
    }
    Cow::Owned(
        raw.chars()
            .map(|ch| match ch {
                '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(ch) - 0xFEE0).unwrap_or(ch),
                other => other,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Point, SemanticsTree, audit_semantics_tree};

    const IDS: [NodeId; 4] = [NodeId(21), NodeId(22), NodeId(23), NodeId(24)];

    fn key(k: Key) -> InputEvent {
        InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers: Modifiers::default(),
        }
    }

    fn key_mod(k: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key: k,
            repeat: false,
            modifiers,
        }
    }

    fn click(target: Option<NodeId>) -> InputEvent {
        InputEvent::PointerDown {
            position: Point::default(),
            button: PointerButton::Primary,
            target,
        }
    }

    fn audit_segmented(field: &TimeField, focused: Option<NodeId>) -> SemanticsTree {
        let root = NodeId(1);
        let group_rect = Rect {
            x: 10.0,
            y: 10.0,
            width: 160.0,
            height: 32.0,
        };
        let mut tree = SemanticsTree::new(root).with_focus(focused);
        tree.push(
            SemanticsNode::new(root, Role::Window, "Test")
                .with_bounds(Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 400.0,
                    height: 200.0,
                })
                .with_children([field.id()]),
        );
        tree.push(field.group_semantics(IDS, "Meeting time", group_rect));
        for (i, segment) in field.segments().into_iter().enumerate() {
            let id = field.segment_node_id(IDS, segment).unwrap();
            let bounds = Rect {
                x: 10.0 + i as f64 * 40.0,
                y: 10.0,
                width: 32.0,
                height: 32.0,
            };
            tree.push(field.segment_semantics(id, segment, bounds));
        }
        assert_eq!(audit_semantics_tree(&tree), Vec::new());
        tree
    }

    #[test]
    fn segmented_focus_arrow_navigation_and_colon_click() {
        let mut tf = TimeField::new(NodeId(20), TimeValue::new(14, 30, 0))
            .with_hour_cycle(HourCycle::H24)
            .with_seconds(true);
        assert_eq!(tf.hour_cycle(), HourCycle::H24);
        assert!(tf.shows_seconds());
        assert_eq!(
            tf.segments(),
            vec![TimeSegment::Hour, TimeSegment::Minute, TimeSegment::Second]
        );

        // Focus Minute directly via set_segment_focused.
        let eff = tf.set_segment_focused(IDS, Some(IDS[1]));
        assert_eq!(eff, vec![Effect::SetFocus(IDS[1]), Effect::RequestRedraw]);
        assert!(tf.is_focused());
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        assert_eq!(tf.active_segment_id(IDS), IDS[1]);

        // ArrowRight moves Minute -> Second with SetFocus(IDS[2]).
        let right = tf.handle_segment_event(IDS, &key(Key::ArrowRight));
        assert_eq!(tf.active_segment(), TimeSegment::Second);
        assert!(right.contains(&Effect::SetFocus(IDS[2])));

        // ArrowLeft twice moves Second -> Minute -> Hour.
        let left1 = tf.handle_segment_event(IDS, &key(Key::ArrowLeft));
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        assert!(left1.contains(&Effect::SetFocus(IDS[1])));
        let left2 = tf.handle_segment_event(IDS, &key(Key::ArrowLeft));
        assert_eq!(tf.active_segment(), TimeSegment::Hour);
        assert!(left2.contains(&Effect::SetFocus(IDS[0])));

        // Clicking colon / group container keeps focus on active segment instead of blurring.
        tf.select_segment(TimeSegment::Minute);
        let colon_while_focused = tf.handle_segment_event(IDS, &click(Some(tf.id())));
        assert!(tf.is_focused());
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        assert!(colon_while_focused.is_empty());

        // Clicking outside blurs, then clicking colon acquires focus on active segment.
        let blur = tf.handle_segment_event(IDS, &click(None));
        assert!(!tf.is_focused());
        assert_eq!(blur, vec![Effect::ClearFocus, Effect::RequestRedraw]);
        let acquire = tf.handle_segment_event(IDS, &click(Some(tf.id())));
        assert!(tf.is_focused());
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        assert_eq!(
            acquire,
            vec![Effect::SetFocus(IDS[1]), Effect::RequestRedraw]
        );

        // Clicking a hidden segment (DayPeriod in H24) blurs.
        let hidden = tf.handle_segment_event(IDS, &click(Some(IDS[3])));
        assert!(!tf.is_focused());
        assert_eq!(hidden, vec![Effect::ClearFocus, Effect::RequestRedraw]);
    }

    #[test]
    fn page_up_down_home_end_copy_and_modifier_guard() {
        let mut tf = TimeField::new(NodeId(20), TimeValue::new(23, 58, 2))
            .with_hour_cycle(HourCycle::H24)
            .with_seconds(true);
        let _ = tf.set_segment_focused(IDS, Some(IDS[0]));

        // Hour PageUp (+2) wraps 23 -> 01; PageDown (-2) wraps 01 -> 23.
        let _ = tf.handle_segment_event(IDS, &key(Key::PageUp));
        assert_eq!(tf.value().hour, 1);
        let _ = tf.handle_segment_event(IDS, &key(Key::PageDown));
        assert_eq!(tf.value().hour, 23);

        // Minute PageUp (+5) wraps 58 -> 03; PageDown (-5) wraps 03 -> 58.
        let _ = tf.handle_segment_event(IDS, &key(Key::ArrowRight));
        let _ = tf.handle_segment_event(IDS, &key(Key::PageUp));
        assert_eq!(tf.value().minute, 3);
        let _ = tf.handle_segment_event(IDS, &key(Key::PageDown));
        assert_eq!(tf.value().minute, 58);

        // Second PageUp (+5) and PageDown (-5).
        let _ = tf.handle_segment_event(IDS, &key(Key::ArrowRight));
        let _ = tf.handle_segment_event(IDS, &key(Key::PageUp));
        assert_eq!(tf.value().second, 7);
        let _ = tf.handle_segment_event(IDS, &key(Key::PageDown));
        assert_eq!(tf.value().second, 2);

        // Home / End clamp to segment bounds (Second: 0..=59).
        let _ = tf.handle_segment_event(IDS, &key(Key::Home));
        assert_eq!(tf.value().second, 0);
        let _ = tf.handle_segment_event(IDS, &key(Key::End));
        assert_eq!(tf.value().second, 59);

        // Primary+C (ctrl or meta, without alt) copies formatted string.
        let ctrl_c = tf.handle_segment_event(
            IDS,
            &key_mod(
                Key::Character("c".into()),
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
        );
        assert_eq!(ctrl_c, vec![Effect::CopyToClipboard("23:58:59".into())]);
        let meta_c = tf.handle_segment_event(
            IDS,
            &key_mod(
                Key::Character("C".into()),
                Modifiers {
                    meta: true,
                    ..Default::default()
                },
            ),
        );
        assert_eq!(meta_c, vec![Effect::CopyToClipboard("23:58:59".into())]);

        // Modifier chords (except Primary+C) are ignored.
        assert!(
            tf.handle_segment_event(
                IDS,
                &key_mod(
                    Key::ArrowUp,
                    Modifiers {
                        ctrl: true,
                        ..Default::default()
                    }
                ),
            )
            .is_empty()
        );
        assert!(
            tf.handle_segment_event(
                IDS,
                &key_mod(
                    Key::Character("1".into()),
                    Modifiers {
                        alt: true,
                        ..Default::default()
                    }
                ),
            )
            .is_empty()
        );
        assert!(
            tf.handle_segment_event(
                IDS,
                &key_mod(
                    Key::Character("c".into()),
                    Modifiers {
                        ctrl: true,
                        alt: true,
                        ..Default::default()
                    }
                ),
            )
            .is_empty()
        );
        assert_eq!(tf.value(), TimeValue::new(23, 58, 59));

        // H12 DayPeriod PageUp/PageDown + Hour wrapping across noon/midnight.
        let mut h12 = TimeField::new(NodeId(20), TimeValue::new(11, 15, 0))
            .with_hour_cycle(HourCycle::H12)
            .with_seconds(false);
        let _ = h12.set_segment_focused(IDS, Some(IDS[0]));
        let _ = h12.handle_segment_event(IDS, &key(Key::PageUp));
        assert_eq!(h12.formatted(), "01:15 PM");
        let _ = h12.handle_segment_event(IDS, &key(Key::Home));
        assert_eq!(h12.value().hour, 13);
        let _ = h12.handle_segment_event(IDS, &key(Key::End));
        assert_eq!(h12.value().hour, 12);
        let _ = h12.set_segment_focused(IDS, Some(IDS[3]));
        let _ = h12.handle_segment_event(IDS, &key(Key::PageUp));
        assert_eq!(h12.formatted(), "12:15 AM");
    }

    #[test]
    fn disabled_and_read_only_states_and_typing_normalization() {
        let mut tf = TimeField::new(NodeId(20), TimeValue::new(10, 20, 30)).with_seconds(true);
        let _ = tf.set_segment_focused(IDS, Some(IDS[0]));

        // Full-width digits + Backspace pending reset + ':' segment advance.
        let _ = tf.handle_segment_event(IDS, &key(Key::Character("１".into())));
        let _ = tf.handle_segment_event(IDS, &key(Key::Backspace));
        let _ = tf.handle_segment_event(IDS, &key(Key::Character("0".into())));
        let _ = tf.handle_segment_event(IDS, &key(Key::Character("9".into())));
        assert_eq!(tf.value().hour, 9);
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        let _ = tf.handle_segment_event(IDS, &key(Key::Character(":".into())));
        assert_eq!(tf.active_segment(), TimeSegment::Second);

        // Read-only allows focus/navigation/copy, blocks edits.
        let ro_eff = tf.set_read_only(true);
        assert_eq!(ro_eff, vec![Effect::RequestRedraw]);
        assert!(tf.set_read_only(true).is_empty());
        assert!(tf.is_read_only());

        let nav = tf.handle_segment_event(IDS, &key(Key::ArrowLeft));
        assert_eq!(tf.active_segment(), TimeSegment::Minute);
        assert!(nav.contains(&Effect::SetFocus(IDS[1])));
        let copy = tf.handle_segment_event(
            IDS,
            &key_mod(
                Key::Character("c".into()),
                Modifiers {
                    ctrl: true,
                    ..Default::default()
                },
            ),
        );
        assert_eq!(copy, vec![Effect::CopyToClipboard("09:20:30".into())]);

        for blocked in [
            key(Key::ArrowUp),
            key(Key::PageUp),
            key(Key::Home),
            key(Key::End),
            key(Key::Character("5".into())),
            InputEvent::ClipboardPaste("12:00:00".into()),
            InputEvent::ImeCommit("12:00:00".into()),
            InputEvent::SemanticAction {
                target: IDS[1],
                action: SemanticAction::Increment,
            },
            InputEvent::SemanticAction {
                target: IDS[1],
                action: SemanticAction::SetValue(45.0),
            },
            InputEvent::SemanticAction {
                target: IDS[1],
                action: SemanticAction::SetText("45".into()),
            },
        ] {
            assert!(tf.handle_segment_event(IDS, &blocked).is_empty());
        }
        assert_eq!(tf.value(), TimeValue::new(9, 20, 30));

        // set_disabled clears focus, resets entry, and ignores all events.
        let dis_eff = tf.set_disabled(true);
        assert_eq!(dis_eff, vec![Effect::ClearFocus, Effect::RequestRedraw]);
        assert!(tf.is_disabled());
        assert!(!tf.is_focused());
        assert!(
            tf.handle_segment_event(IDS, &click(Some(IDS[0])))
                .is_empty()
        );
        assert!(
            tf.handle_segment_event(
                IDS,
                &InputEvent::SemanticAction {
                    target: IDS[0],
                    action: SemanticAction::Focus
                },
            )
            .is_empty()
        );
        assert_eq!(tf.set_disabled(false), vec![Effect::RequestRedraw]);
        assert!(!tf.is_disabled());
    }

    #[test]
    fn twelve_hour_draft_rejects_zero_and_steps_from_the_visible_valid_digit() {
        let mut field =
            TimeField::new(NodeId(20), TimeValue::new(14, 30, 0)).with_hour_cycle(HourCycle::H12);
        field.set_segment_focused(IDS, Some(IDS[0]));
        for digit in ["0", "0"] {
            assert!(
                !field
                    .handle_segment_event(IDS, &key(Key::Character(digit.into())))
                    .iter()
                    .any(|effect| matches!(effect, Effect::ValueChanged { .. }))
            );
        }
        assert_eq!(field.formatted(), "02:30 PM");
        assert_eq!(field.active_segment(), TimeSegment::Hour);
        assert_eq!(field.error_message().as_deref(), Some("Hour must be 1–12."));
        field.handle_segment_event(IDS, &key(Key::Character("1".into())));
        assert_eq!(field.segment_editor(TimeSegment::Hour).unwrap().text(), "1");
        field.handle_segment_event(IDS, &key(Key::ArrowDown));
        assert_eq!(field.formatted(), "12:30 PM");
        assert!(field.error_message().is_none());
        audit_segmented(&field, Some(IDS[0]));
    }

    #[test]
    fn group_and_segment_semantics_pass_audit_for_h24_and_h12() {
        let mut h24 = TimeField::new(NodeId(20), TimeValue::new(14, 30, 45))
            .with_hour_cycle(HourCycle::H24)
            .with_seconds(true);
        let _ = h24.set_segment_focused(IDS, Some(IDS[0]));
        let h24_tree = audit_segmented(&h24, Some(IDS[0]));
        let group = h24_tree.find(NodeId(20)).unwrap();
        assert_eq!(group.role, Role::Group);
        assert_eq!(group.children, vec![IDS[0], IDS[1], IDS[2]]);
        let hour = h24_tree.find(IDS[0]).unwrap();
        assert_eq!(hour.role, Role::SpinButton);
        assert_eq!(hour.label, "Hour");
        assert_eq!(hour.value, Some(14.0));
        assert_eq!(
            (hour.range.unwrap().min, hour.range.unwrap().max),
            (0.0, 23.0)
        );
        let minute = h24_tree.find(IDS[1]).unwrap();
        assert_eq!(minute.value, Some(30.0));
        assert_eq!(
            (minute.range.unwrap().min, minute.range.unwrap().max),
            (0.0, 59.0)
        );
        let second = h24_tree.find(IDS[2]).unwrap();
        assert_eq!(second.value, Some(45.0));
        assert_eq!(
            (second.range.unwrap().min, second.range.unwrap().max),
            (0.0, 59.0)
        );

        let mut h12 = TimeField::new(NodeId(20), TimeValue::new(14, 5, 0))
            .with_hour_cycle(HourCycle::H12)
            .with_seconds(false);
        let _ = h12.set_segment_focused(IDS, Some(IDS[3]));
        let h12_tree = audit_segmented(&h12, Some(IDS[3]));
        let h12_group = h12_tree.find(NodeId(20)).unwrap();
        assert_eq!(h12_group.children, vec![IDS[0], IDS[1], IDS[3]]);
        let h12_hour = h12_tree.find(IDS[0]).unwrap();
        assert_eq!(h12_hour.value, Some(2.0));
        assert_eq!(
            (h12_hour.range.unwrap().min, h12_hour.range.unwrap().max),
            (1.0, 12.0)
        );
        let h12_min = h12_tree.find(IDS[1]).unwrap();
        assert_eq!(h12_min.value, Some(5.0));
        assert_eq!(
            (h12_min.range.unwrap().min, h12_min.range.unwrap().max),
            (0.0, 59.0)
        );
        let day_period = h12_tree.find(IDS[3]).unwrap();
        assert_eq!(day_period.role, Role::SpinButton);
        assert_eq!(day_period.label, "Day period");
        assert_eq!(day_period.value, Some(1.0));
        assert_eq!(day_period.value_text.as_deref(), Some("PM"));
        assert_eq!(
            (day_period.range.unwrap().min, day_period.range.unwrap().max),
            (0.0, 1.0)
        );

        let disabled = h12.with_disabled(true);
        let dis_tree = audit_segmented(&disabled, None);
        assert!(dis_tree.find(NodeId(20)).unwrap().disabled);
        assert!(dis_tree.find(IDS[0]).unwrap().disabled);
        assert!(dis_tree.find(IDS[3]).unwrap().disabled);
    }
}
