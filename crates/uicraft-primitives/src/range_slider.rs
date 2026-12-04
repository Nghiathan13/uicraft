//! Primitive `RangeSlider` (Multi-Thumb Slider 2 đầu `low` / `high` + hỗ trợ cả Horizontal & Vertical)
//! chuẩn WAI-ARIA APG Slider (Multi-Thumb):
//! - Giữ chặt bất biến `min <= low <= high - min_gap <= max` (2 đầu trượt không bao giờ cắt chéo nhau).
//! - A rail press previews the nearest thumb. Grab a thumb to move it from the point pressed.
//! - Releasing the pointer commits the change. Escape or loss of focus cancels the preview.
//! - Supports arrow keys, `PageUp`/`PageDown`, `Home`/`End`, and semantic actions on each thumb.
//! - Xuất 2 `SemanticsNode` chuẩn `Role::Slider` có dải `min`/`max` động ràng buộc lẫn nhau!
//!
//! Spec: W3C WAI-ARIA APG Slider (Multi-Thumb) Pattern

use std::borrow::Cow;

use uicraft_behaviors::{
    DragBehavior, Effect, InputEvent, Key, NodeId, Orientation, Point, PointerButton, Rect, Role,
    SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeThumb {
    Low,
    High,
}

#[derive(Debug, Clone, Copy)]
struct PointerEdit {
    thumb: RangeThumb,
    grab_offset: Option<f64>,
    value: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct RangeSlider {
    low_id: NodeId,
    high_id: NodeId,
    track_id: Option<NodeId>,
    min: f64,
    max: f64,
    step: f64,
    min_gap: f64,
    low: f64,
    high: f64,
    orientation: Orientation,
    disabled: bool,
    focused: Option<RangeThumb>,
    pointer: Option<PointerEdit>,
    drag: DragBehavior,
}

impl RangeSlider {
    pub fn new(
        low_id: NodeId,
        high_id: NodeId,
        min: f64,
        max: f64,
        step: f64,
        initial_low: f64,
        initial_high: f64,
    ) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() {
            if min <= max { (min, max) } else { (max, min) }
        } else {
            (0.0, 100.0)
        };
        let step = if step.is_finite() {
            step.max(0.0001)
        } else {
            1.0
        };
        let mut slider = Self {
            low_id,
            high_id,
            track_id: None,
            min,
            max,
            step,
            min_gap: 0.0,
            low: min,
            high: max,
            orientation: Orientation::Horizontal,
            disabled: false,
            focused: None,
            pointer: None,
            drag: DragBehavior::new().with_threshold(4.0),
        };
        slider.low = slider.snap(RangeThumb::Low, initial_low);
        slider.high = slider.snap(RangeThumb::High, initial_high);
        slider
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn with_track_id(mut self, track_id: NodeId) -> Self {
        self.track_id = Some(track_id);
        self
    }

    pub fn with_min_gap(mut self, min_gap: f64) -> Self {
        let gap = if min_gap.is_finite() { min_gap } else { 0.0 };
        self.min_gap = gap.max(0.0).min(self.max - self.min);
        if self.high - self.low < self.min_gap {
            self.high = (self.low + self.min_gap).min(self.max);
            self.low = (self.high - self.min_gap).max(self.min);
        }
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        if disabled {
            let _ = self.set_disabled(true);
        } else {
            self.disabled = false;
        }
        self
    }

    pub fn set_disabled(&mut self, disabled: bool) -> Vec<Effect> {
        if self.disabled == disabled {
            return Vec::new();
        }
        let mut effects = if disabled {
            self.set_focused(None)
        } else {
            Vec::new()
        };
        self.disabled = disabled;
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub const fn low_id(&self) -> NodeId {
        self.low_id
    }

    pub const fn high_id(&self) -> NodeId {
        self.high_id
    }

    pub const fn contains(&self, id: NodeId) -> bool {
        id.0 == self.low_id.0 || id.0 == self.high_id.0
    }

    pub const fn min(&self) -> f64 {
        self.min
    }

    pub const fn max(&self) -> f64 {
        self.max
    }

    pub const fn step(&self) -> f64 {
        self.step
    }

    pub const fn min_gap(&self) -> f64 {
        self.min_gap
    }

    /// The displayed lower value, including reversible pointer feedback.
    pub const fn low(&self) -> f64 {
        match self.pointer {
            Some(PointerEdit {
                thumb: RangeThumb::Low,
                value: Some(value),
                ..
            }) => value,
            _ => self.low,
        }
    }

    /// The displayed upper value, including reversible pointer feedback.
    pub const fn high(&self) -> f64 {
        match self.pointer {
            Some(PointerEdit {
                thumb: RangeThumb::High,
                value: Some(value),
                ..
            }) => value,
            _ => self.high,
        }
    }

    /// The accepted values reported by `Effect::ValueChanged`.
    pub const fn committed_range(&self) -> (f64, f64) {
        (self.low, self.high)
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub const fn focused_thumb(&self) -> Option<RangeThumb> {
        self.focused
    }

    pub const fn dragging_thumb(&self) -> Option<RangeThumb> {
        match self.pointer {
            Some(pointer) => Some(pointer.thumb),
            None => None,
        }
    }

    pub const fn is_dragging(&self) -> bool {
        self.pointer.is_some()
    }

    pub fn fractions(&self) -> (f64, f64) {
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON {
            (0.0, 1.0)
        } else {
            (
                ((self.low() - self.min) / span).clamp(0.0, 1.0),
                ((self.high() - self.min) / span).clamp(0.0, 1.0),
            )
        }
    }

    fn snap(&self, thumb: RangeThumb, raw: f64) -> f64 {
        if !raw.is_finite() {
            return self.thumb_value(thumb);
        }
        let (min, max) = self.thumb_limits(thumb, self.low, self.high);
        let clamped = raw.clamp(min, max);
        let steps = ((clamped - self.min) / self.step).round();
        let snapped = (self.min + steps * self.step).clamp(min, max);
        let distance = (clamped - snapped).abs();
        if clamped - min < distance {
            min
        } else if max - clamped < distance {
            max
        } else {
            snapped
        }
    }

    fn thumb_limits(&self, thumb: RangeThumb, low: f64, high: f64) -> (f64, f64) {
        match thumb {
            RangeThumb::Low => (self.min, (high - self.min_gap).max(self.min)),
            RangeThumb::High => ((low + self.min_gap).min(self.max), self.max),
        }
    }

    const fn thumb_id(&self, thumb: RangeThumb) -> NodeId {
        match thumb {
            RangeThumb::Low => self.low_id,
            RangeThumb::High => self.high_id,
        }
    }

    const fn thumb_value(&self, thumb: RangeThumb) -> f64 {
        match thumb {
            RangeThumb::Low => self.low,
            RangeThumb::High => self.high,
        }
    }

    pub fn set_focused(&mut self, thumb: Option<RangeThumb>) -> Vec<Effect> {
        if self.disabled && thumb.is_some() {
            return Vec::new();
        }
        if self.focused == thumb {
            return Vec::new();
        }
        let mut effects = self.cancel_pointer();
        self.focused = thumb;
        effects.push(match thumb {
            Some(t) => Effect::SetFocus(self.thumb_id(t)),
            None => Effect::ClearFocus,
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    pub fn set_low(&mut self, value: f64) -> Vec<Effect> {
        self.set_thumb_value(RangeThumb::Low, value)
    }

    pub fn set_high(&mut self, value: f64) -> Vec<Effect> {
        self.set_thumb_value(RangeThumb::High, value)
    }

    fn set_thumb_value(&mut self, thumb: RangeThumb, raw: f64) -> Vec<Effect> {
        if !raw.is_finite() {
            return Vec::new();
        }
        let mut effects = self.cancel_pointer();
        let next = self.snap(thumb, raw);
        self.commit_thumb_value(thumb, next, &mut effects);
        effects
    }

    fn commit_thumb_value(&mut self, thumb: RangeThumb, next: f64, effects: &mut Vec<Effect>) {
        let current = match thumb {
            RangeThumb::Low => &mut self.low,
            RangeThumb::High => &mut self.high,
        };
        if (*current - next).abs() < f64::EPSILON {
            return;
        }
        *current = next;
        effects.push(Effect::ValueChanged {
            target: self.thumb_id(thumb),
            value: next,
        });
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
    }

    fn move_by_steps(&mut self, thumb: RangeThumb, steps: f64) -> Vec<Effect> {
        let index = (self.thumb_value(thumb) - self.min) / self.step;
        let rounded = index.round();
        let index = if (index - rounded).abs() <= f64::EPSILON * index.max(1.0) * 4.0 {
            rounded
        } else if steps > 0.0 {
            index.floor()
        } else {
            index.ceil()
        };
        self.set_thumb_value(thumb, self.min + (index + steps) * self.step)
    }

    fn cancel_pointer(&mut self) -> Vec<Effect> {
        self.pointer = None;
        self.drag.cancel()
    }

    fn on_axis(&self, position: Point) -> Point {
        Point {
            x: match self.orientation {
                Orientation::Horizontal => position.x,
                Orientation::Vertical => -position.y,
            },
            y: 0.0,
        }
    }

    fn track_axis(&self, track: Rect) -> (f64, f64) {
        match self.orientation {
            Orientation::Horizontal => (track.x, track.width),
            Orientation::Vertical => (-(track.y + track.height), track.height),
        }
    }

    fn value_from_axis(&self, axis: f64, track: Rect, fallback: f64) -> f64 {
        let (origin, length) = self.track_axis(track);
        if length <= 0.0 || !length.is_finite() || !origin.is_finite() || !axis.is_finite() {
            return fallback;
        }
        let fraction = ((axis - origin) / length).clamp(0.0, 1.0);
        self.min + fraction * (self.max - self.min)
    }

    fn nearest_thumb(&self, val: f64) -> RangeThumb {
        let d_low = (val - self.low).abs();
        let d_high = (val - self.high).abs();
        if d_low < d_high || ((d_low - d_high).abs() < f64::EPSILON && val <= self.low) {
            RangeThumb::Low
        } else {
            RangeThumb::High
        }
    }

    /// Handle input when the rail also defines the pointer target.
    pub fn handle_event(&mut self, event: &InputEvent, track_rect: Rect) -> Vec<Effect> {
        self.handle_event_with_bounds(event, track_rect, track_rect)
    }

    /// Use the painted rail for value geometry and the full bounds to accept or cancel a click.
    pub fn handle_event_with_bounds(
        &mut self,
        event: &InputEvent,
        track_rect: Rect,
        bounds: Rect,
    ) -> Vec<Effect> {
        if let InputEvent::WindowFocused(false) = event {
            return self.cancel_pointer();
        }
        if self.disabled {
            return Vec::new();
        }

        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary && !self.is_dragging() => {
                let axis = self.on_axis(*position);
                let value_at_pointer = self.value_from_axis(axis.x, track_rect, self.low);
                let picked = if *target == Some(self.low_id) {
                    Some((RangeThumb::Low, true))
                } else if *target == Some(self.high_id) {
                    Some((RangeThumb::High, true))
                } else if self.track_id.is_some_and(|tid| *target == Some(tid))
                    || bounds.contains(*position)
                {
                    Some((self.nearest_thumb(value_at_pointer), false))
                } else {
                    None
                };

                let Some((thumb, grabbed_thumb)) = picked else {
                    return self.set_focused(None);
                };
                let grab_offset = grabbed_thumb.then(|| {
                    let (low, high) = self.fractions();
                    let fraction = if thumb == RangeThumb::Low { low } else { high };
                    let (origin, length) = self.track_axis(track_rect);
                    axis.x - (origin + fraction * length)
                });
                let mut effects = self.set_focused(Some(thumb));
                self.pointer = Some(PointerEdit {
                    thumb,
                    grab_offset,
                    value: (!grabbed_thumb).then(|| self.snap(thumb, value_at_pointer)),
                });
                effects.extend(self.drag.pointer_down(*button, self.thumb_id(thumb), axis));
                effects
            }
            InputEvent::PointerMoved { position, .. } => {
                let Some(mut edit) = self.pointer else {
                    return Vec::new();
                };
                let axis = self.on_axis(*position);
                let dragging = self.drag.pointer_move(axis).is_some();
                let next = (dragging || (edit.grab_offset.is_none() && bounds.contains(*position)))
                    .then(|| self.pointer_value(edit, axis.x, track_rect));
                if edit.value != next {
                    edit.value = next;
                    self.pointer = Some(edit);
                    return vec![Effect::RequestRedraw];
                }
                Vec::new()
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                let Some(edit) = self.pointer.take() else {
                    return Vec::new();
                };
                let accept = self.drag.is_dragging()
                    || (edit.grab_offset.is_none() && bounds.contains(*position));
                let mut effects = self.drag.pointer_up(PointerButton::Primary);
                if accept {
                    let next = self.pointer_value(edit, self.on_axis(*position).x, track_rect);
                    self.commit_thumb_value(edit.thumb, next, &mut effects);
                }
                effects
            }
            InputEvent::KeyDown { key, modifiers, .. }
                if !modifiers.ctrl && !modifiers.alt && !modifiers.meta =>
            {
                if *key == Key::Escape {
                    return self.cancel_pointer();
                }
                let Some(thumb) = self.focused else {
                    return Vec::new();
                };
                let large_steps = ((self.max - self.min) / self.step / 10.0).round().max(1.0);
                match key {
                    Key::ArrowRight | Key::ArrowUp => self.move_by_steps(thumb, 1.0),
                    Key::ArrowLeft | Key::ArrowDown => self.move_by_steps(thumb, -1.0),
                    Key::PageUp => self.move_by_steps(thumb, large_steps),
                    Key::PageDown => self.move_by_steps(thumb, -large_steps),
                    Key::Home => self.set_thumb_value(thumb, self.min),
                    Key::End => self.set_thumb_value(thumb, self.max),
                    _ => Vec::new(),
                }
            }
            InputEvent::SemanticAction { target, action } => {
                let thumb = if *target == self.low_id {
                    RangeThumb::Low
                } else if *target == self.high_id {
                    RangeThumb::High
                } else {
                    return Vec::new();
                };
                match *action {
                    SemanticAction::Focus => self.set_focused(Some(thumb)),
                    SemanticAction::Increment => self.move_by_steps(thumb, 1.0),
                    SemanticAction::Decrement => self.move_by_steps(thumb, -1.0),
                    SemanticAction::SetValue(v) => self.set_thumb_value(thumb, v),
                    _ => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }

    fn pointer_value(&self, edit: PointerEdit, axis: f64, track: Rect) -> f64 {
        let current = self.thumb_value(edit.thumb);
        let value = self.value_from_axis(axis - edit.grab_offset.unwrap_or(0.0), track, current);
        // Returning to the starting point must preserve even a value off the step grid.
        if edit.grab_offset.is_some()
            && (value - current).abs() <= f64::EPSILON * current.abs().max(1.0) * 4.0
        {
            current
        } else {
            self.snap(edit.thumb, value)
        }
    }

    /// Xuất cặp `SemanticsNode` chuẩn WAI-ARIA APG Multi-Thumb Slider (dải min/max động theo nhau).
    pub fn semantics_nodes(
        &self,
        low_label: impl Into<Cow<'static, str>>,
        high_label: impl Into<Cow<'static, str>>,
        low_bounds: Rect,
        high_bounds: Rect,
    ) -> [SemanticsNode; 2] {
        let low = self.low();
        let high = self.high();
        let (low_min, low_max) = self.thumb_limits(RangeThumb::Low, low, high);
        let (high_min, high_max) = self.thumb_limits(RangeThumb::High, low, high);
        [
            SemanticsNode::new(self.low_id, Role::Slider, low_label)
                .with_bounds(low_bounds)
                .with_orientation(self.orientation)
                .with_numeric(low, low_min, low_max, self.step)
                .with_disabled(self.disabled),
            SemanticsNode::new(self.high_id, Role::Slider, high_label)
                .with_bounds(high_bounds)
                .with_orientation(self.orientation)
                .with_numeric(high, high_min, high_max, self.step)
                .with_disabled(self.disabled),
        ]
    }

    /// Xuất cặp `SemanticsNode` kèm `aria-valuetext` tùy chỉnh cho từng đầu trượt.
    pub fn semantics_nodes_with_value_text(
        &self,
        low_label: impl Into<Cow<'static, str>>,
        low_value_text: impl Into<Cow<'static, str>>,
        high_label: impl Into<Cow<'static, str>>,
        high_value_text: impl Into<Cow<'static, str>>,
        low_bounds: Rect,
        high_bounds: Rect,
    ) -> [SemanticsNode; 2] {
        let [mut lo, mut hi] = self.semantics_nodes(low_label, high_label, low_bounds, high_bounds);
        let low_text: Cow<'static, str> = low_value_text.into();
        if !low_text.is_empty() {
            lo = lo.with_value_text(low_text.into_owned());
        }
        let high_text: Cow<'static, str> = high_value_text.into();
        if !high_text.is_empty() {
            hi = hi.with_value_text(high_text.into_owned());
        }
        [lo, hi]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, NumericRange, SemanticsTree, audit_semantics_tree};

    fn track() -> Rect {
        Rect {
            x: 100.0,
            y: 20.0,
            width: 200.0,
            height: 20.0,
        }
    }

    #[test]
    fn range_slider_enforces_min_gap_non_crossing_and_keyboard_navigation() {
        let rect = track();
        let mut rs =
            RangeSlider::new(NodeId(1), NodeId(2), 0.0, 100.0, 5.0, 25.0, 75.0).with_min_gap(10.0);
        assert_eq!(rs.min(), 0.0);
        assert_eq!(rs.max(), 100.0);
        assert_eq!(rs.step(), 5.0);
        assert_eq!(rs.min_gap(), 10.0);
        assert!(rs.contains(NodeId(1)));
        assert!(rs.contains(NodeId(2)));
        assert!(!rs.contains(NodeId(3)));

        // Focus Low and step with arrows, PageUp/PageDown, End, Home.
        assert!(
            rs.set_focused(Some(RangeThumb::Low))
                .contains(&Effect::SetFocus(NodeId(1)))
        );
        for (key, expected_low) in [
            (Key::ArrowRight, 30.0),
            (Key::ArrowUp, 35.0),
            (Key::ArrowLeft, 30.0),
            (Key::ArrowDown, 25.0),
            (Key::PageUp, 35.0),
            (Key::PageDown, 25.0),
            (Key::End, 65.0),
            (Key::Home, 0.0),
        ] {
            rs.handle_event(
                &InputEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                rect,
            );
            assert_eq!(rs.low(), expected_low);
            assert_eq!(rs.high(), 75.0);
        }

        // Low cannot cross High - min_gap (75 - 10 = 65).
        assert!(rs.set_low(95.0).contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 65.0,
        }));
        assert_eq!(rs.low(), 65.0);

        // Focus High: Home stops at low + min_gap (75), End goes to max (100).
        rs.set_focused(Some(RangeThumb::High));
        rs.handle_event(
            &InputEvent::KeyDown {
                key: Key::End,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            rect,
        );
        assert_eq!(rs.high(), 100.0);
        rs.handle_event(
            &InputEvent::KeyDown {
                key: Key::Home,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            rect,
        );
        assert_eq!(rs.high(), 75.0);

        // Modifier chords must be ignored.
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
            assert!(
                rs.handle_event(
                    &InputEvent::KeyDown {
                        key: Key::ArrowRight,
                        repeat: false,
                        modifiers,
                    },
                    rect,
                )
                .is_empty()
            );
            assert_eq!(rs.high(), 75.0);
        }
    }

    #[test]
    fn range_slider_track_click_picks_nearest_secondary_up_keeps_drag_and_blur_clears() {
        let rect = track();
        let mut rs =
            RangeSlider::new(NodeId(1), NodeId(2), 0.0, 100.0, 5.0, 25.0, 75.0).with_min_gap(10.0);

        // Click on track near Low (15% -> x = 130) focuses & drags Low.
        let down = rs.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 130.0, y: 30.0 },
                button: PointerButton::Primary,
                target: None,
            },
            rect,
        );
        assert!(down.contains(&Effect::SetFocus(NodeId(1))));
        assert!(down.contains(&Effect::CapturePointer(NodeId(1))));
        assert_eq!(rs.focused_thumb(), Some(RangeThumb::Low));
        assert_eq!(rs.dragging_thumb(), Some(RangeThumb::Low));
        assert!(rs.is_dragging());
        assert_eq!(rs.low(), 15.0);
        assert_eq!(rs.committed_range(), (25.0, 75.0));
        assert!(
            !down
                .iter()
                .any(|effect| matches!(effect, Effect::ValueChanged { .. }))
        );

        // Secondary pointer up must NOT cancel active primary drag.
        assert!(
            rs.handle_event(
                &InputEvent::PointerUp {
                    position: Point { x: 130.0, y: 30.0 },
                    button: PointerButton::Secondary,
                    target: None,
                },
                rect,
            )
            .is_empty()
        );
        assert!(rs.is_dragging());
        assert_eq!(rs.dragging_thumb(), Some(RangeThumb::Low));

        // Out-of-bounds drag continues via pointer capture and clamps at High - min_gap.
        rs.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 999.0, y: 500.0 },
                target: None,
            },
            rect,
        );
        assert_eq!(rs.low(), 65.0);

        // Primary pointer up releases pointer capture and clears dragging.
        let up = rs.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 999.0, y: 500.0 },
                button: PointerButton::Primary,
                target: None,
            },
            rect,
        );
        assert!(up.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(up.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 65.0
        }));
        assert_eq!(rs.committed_range(), (65.0, 75.0));
        assert!(!rs.is_dragging());
        assert_eq!(rs.dragging_thumb(), None);

        // Click on track near High (90% -> x = 280) switches focus and drags High.
        let down_hi = rs.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 280.0, y: 30.0 },
                button: PointerButton::Primary,
                target: None,
            },
            rect,
        );
        assert!(down_hi.contains(&Effect::SetFocus(NodeId(2))));
        assert!(down_hi.contains(&Effect::CapturePointer(NodeId(2))));
        assert_eq!(rs.focused_thumb(), Some(RangeThumb::High));
        assert_eq!(rs.high(), 90.0);

        // WindowFocused(false) cancels active drag cleanly.
        let win_blur = rs.handle_event(&InputEvent::WindowFocused(false), rect);
        assert!(win_blur.contains(&Effect::ReleasePointer(NodeId(2))));
        assert!(!rs.is_dragging());
        assert_eq!(rs.high(), 75.0);

        // Start another drag and call set_focused(None) -> cancels drag and clears focus.
        rs.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 280.0, y: 30.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            rect,
        );
        assert!(rs.is_dragging());
        let blur = rs.set_focused(None);
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(2))));
        assert!(blur.contains(&Effect::ClearFocus));
        assert!(!rs.is_dragging());
        assert_eq!(rs.focused_thumb(), None);
    }

    #[test]
    fn range_slider_thumb_grab_keeps_its_offset_and_escape_cancels_the_drag() {
        let rect = track();
        let low = NodeId(1);
        let mut slider = RangeSlider::new(low, NodeId(2), 0.0, 100.0, 5.0, 25.0, 75.0);
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 157.0, y: 30.0 },
                button: PointerButton::Primary,
                target: Some(low),
            },
            rect,
        );
        assert_eq!(slider.low(), 25.0);
        let moved = slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 167.0, y: 10.0 },
                target: Some(low),
            },
            rect,
        );
        assert_eq!(moved, [Effect::RequestRedraw]);
        assert_eq!(slider.low(), 30.0);
        assert_eq!(slider.committed_range(), (25.0, 75.0));

        let effects = slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::Escape,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            rect,
        );
        assert!(effects.contains(&Effect::ReleasePointer(low)));
        assert_eq!(slider.focused_thumb(), Some(RangeThumb::Low));
        assert_eq!(slider.low(), 25.0);
        assert!(!slider.is_dragging());
    }

    #[test]
    fn range_slider_click_can_abort_outside_and_use_the_whole_control_inside() {
        let rail = track();
        let bounds = Rect {
            x: 92.0,
            y: 14.0,
            width: 216.0,
            height: 32.0,
        };
        let mut slider = RangeSlider::new(NodeId(1), NodeId(2), 0.0, 100.0, 5.0, 25.0, 75.0);
        for (release_y, expected) in [(60.0, 25.0), (16.0, 15.0)] {
            slider.handle_event_with_bounds(
                &InputEvent::PointerDown {
                    position: Point { x: 130.0, y: 16.0 },
                    button: PointerButton::Primary,
                    target: None,
                },
                rail,
                bounds,
            );
            assert_eq!(slider.low(), 15.0);
            slider.handle_event_with_bounds(
                &InputEvent::PointerUp {
                    position: Point {
                        x: 130.0,
                        y: release_y,
                    },
                    button: PointerButton::Primary,
                    target: Some(NodeId(1)),
                },
                rail,
                bounds,
            );
            assert_eq!(slider.committed_range(), (expected, 75.0));
            assert_eq!(slider.low(), expected);
        }
    }

    #[test]
    fn range_slider_steps_between_grid_values_and_unaligned_limits() {
        let mut slider = RangeSlider::new(NodeId(1), NodeId(2), 0.0, 10.0, 3.0, 0.0, 6.0);
        slider.set_focused(Some(RangeThumb::High));
        for (key, expected) in [
            (Key::End, 10.0),
            (Key::ArrowLeft, 9.0),
            (Key::ArrowRight, 10.0),
        ] {
            slider.handle_event(
                &InputEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                track(),
            );
            assert_eq!(slider.high(), expected);
        }

        let mut slider =
            RangeSlider::new(NodeId(1), NodeId(2), 0.0, 10.0, 2.0, 2.0, 8.0).with_min_gap(3.0);
        slider.set_focused(Some(RangeThumb::High));
        for (key, expected) in [
            (Key::Home, 5.0),
            (Key::ArrowRight, 6.0),
            (Key::ArrowLeft, 5.0),
        ] {
            slider.handle_event(
                &InputEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                track(),
            );
            assert_eq!(slider.high(), expected);
        }
        let effects = slider.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(2),
                action: SemanticAction::Increment,
            },
            track(),
        );
        assert!(effects.contains(&Effect::ValueChanged {
            target: NodeId(2),
            value: 6.0
        }));
    }

    #[test]
    fn disabled_range_slider_blocks_interactions_and_set_disabled_cancels_drag_and_focus() {
        let rect = track();
        let mut rs =
            RangeSlider::new(NodeId(1), NodeId(2), 0.0, 100.0, 5.0, 20.0, 80.0).with_min_gap(10.0);

        rs.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 140.0, y: 30.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            rect,
        );
        assert!(rs.is_dragging());
        assert_eq!(rs.focused_thumb(), Some(RangeThumb::Low));
        rs.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 160.0, y: 30.0 },
                target: Some(NodeId(1)),
            },
            rect,
        );
        assert_eq!(rs.low(), 30.0);

        let dis = rs.set_disabled(true);
        assert!(dis.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(dis.contains(&Effect::ClearFocus));
        assert!(dis.contains(&Effect::RequestRedraw));
        assert!(rs.is_disabled());
        assert!(!rs.is_dragging());
        assert_eq!(rs.focused_thumb(), None);

        // Disabled blocks focus, pointer, keyboard, and semantic actions.
        assert!(rs.set_focused(Some(RangeThumb::Low)).is_empty());
        assert!(rs.set_focused(Some(RangeThumb::High)).is_empty());
        assert!(
            rs.handle_event(
                &InputEvent::PointerDown {
                    position: Point { x: 260.0, y: 30.0 },
                    button: PointerButton::Primary,
                    target: Some(NodeId(2)),
                },
                rect,
            )
            .is_empty()
        );
        assert!(
            rs.handle_event(
                &InputEvent::KeyDown {
                    key: Key::ArrowRight,
                    repeat: false,
                    modifiers: Modifiers::default(),
                },
                rect,
            )
            .is_empty()
        );
        for target in [NodeId(1), NodeId(2)] {
            for action in [
                SemanticAction::Focus,
                SemanticAction::Increment,
                SemanticAction::Decrement,
                SemanticAction::SetValue(50.0),
            ] {
                assert!(
                    rs.handle_event(&InputEvent::SemanticAction { target, action }, rect)
                        .is_empty()
                );
            }
        }
        assert_eq!(rs.low(), 20.0);
        assert_eq!(rs.high(), 80.0);

        // Re-enabling restores semantic actions & NaN guard remains intact.
        assert!(rs.set_disabled(false).contains(&Effect::RequestRedraw));
        assert!(
            rs.handle_event(
                &InputEvent::SemanticAction {
                    target: NodeId(1),
                    action: SemanticAction::SetValue(f64::NAN),
                },
                rect,
            )
            .is_empty()
        );
        assert_eq!(rs.low(), 20.0);
    }

    #[test]
    fn range_slider_semantic_actions_and_semantics_nodes_with_value_text() {
        let rect = track();
        let mut rs = RangeSlider::new(
            NodeId(10),
            NodeId(11),
            0.0,
            100.0,
            5.0,
            f64::NAN,
            f64::INFINITY,
        )
        .with_min_gap(10.0);
        assert_eq!(rs.low(), 0.0);
        assert_eq!(rs.high(), 100.0);

        rs.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(10),
                action: SemanticAction::Focus,
            },
            rect,
        );
        assert_eq!(rs.focused_thumb(), Some(RangeThumb::Low));
        rs.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(10),
                action: SemanticAction::Increment,
            },
            rect,
        );
        rs.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::Decrement,
            },
            rect,
        );
        rs.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(10),
                action: SemanticAction::SetValue(25.0),
            },
            rect,
        );
        rs.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(11),
                action: SemanticAction::SetValue(75.0),
            },
            rect,
        );
        assert_eq!(rs.low(), 25.0);
        assert_eq!(rs.high(), 75.0);

        let [lo, hi] = rs.semantics_nodes_with_value_text(
            "Minimum price",
            "$25",
            "Maximum price",
            "$75",
            Rect {
                x: 0.0,
                y: 0.0,
                width: 16.0,
                height: 16.0,
            },
            Rect {
                x: 100.0,
                y: 0.0,
                width: 16.0,
                height: 16.0,
            },
        );
        assert_eq!(lo.role, Role::Slider);
        assert_eq!(lo.value, Some(25.0));
        assert_eq!(lo.value_text.as_deref(), Some("$25"));
        assert_eq!(
            lo.range,
            Some(NumericRange {
                min: 0.0,
                max: 65.0,
                step: 5.0
            })
        );
        assert!(!lo.disabled);

        assert_eq!(hi.role, Role::Slider);
        assert_eq!(hi.value, Some(75.0));
        assert_eq!(hi.value_text.as_deref(), Some("$75"));
        assert_eq!(
            hi.range,
            Some(NumericRange {
                min: 35.0,
                max: 100.0,
                step: 5.0
            })
        );
        assert!(!hi.disabled);

        let disabled_rs = RangeSlider::new(NodeId(12), NodeId(13), 0.0, 100.0, 5.0, 20.0, 80.0)
            .with_min_gap(10.0)
            .with_disabled(true);
        let [dlo, dhi] = disabled_rs.semantics_nodes(
            "Locked min",
            "Locked max",
            Rect {
                x: 0.0,
                y: 24.0,
                width: 16.0,
                height: 16.0,
            },
            Rect {
                x: 80.0,
                y: 24.0,
                width: 16.0,
                height: 16.0,
            },
        );
        assert!(dlo.disabled);
        assert!(dhi.disabled);

        let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(10)));
        tree.push(
            SemanticsNode::new(NodeId(0), Role::Window, "App").with_children([
                NodeId(10),
                NodeId(11),
                NodeId(12),
                NodeId(13),
            ]),
        );
        tree.push(lo);
        tree.push(hi);
        tree.push(dlo);
        tree.push(dhi);
        assert!(audit_semantics_tree(&tree).is_empty());
    }
}
