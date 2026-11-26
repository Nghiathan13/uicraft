//! Primitive `RangeSlider` (Multi-Thumb Slider 2 đầu `low` / `high` + hỗ trợ cả Horizontal & Vertical)
//! chuẩn WAI-ARIA APG Slider (Multi-Thumb):
//! - Giữ chặt bất biến `min <= low <= high - min_gap <= max` (2 đầu trượt không bao giờ cắt chéo nhau).
//! - Kéo chuột tự bắt đầu trượt gần nhất (hoặc đúng thumb được bấm) với Pointer Capture.
//! - Hỗ trợ đầy đủ phím mũi tên, `PageUp`/`PageDown` (10× step), `Home`/`End`, và `SemanticAction`.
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

#[derive(Debug, Clone)]
pub struct RangeSlider {
    low_id: NodeId,
    high_id: NodeId,
    min: f64,
    max: f64,
    step: f64,
    min_gap: f64,
    low: f64,
    high: f64,
    orientation: Orientation,
    focused: Option<RangeThumb>,
    dragging: Option<RangeThumb>,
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
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let step = step.max(0.0001);
        let mut slider = Self {
            low_id,
            high_id,
            min,
            max,
            step,
            min_gap: 0.0,
            low: min,
            high: max,
            orientation: Orientation::Horizontal,
            focused: None,
            dragging: None,
            drag: DragBehavior::new(),
        };
        let lo = slider.snap(initial_low).clamp(min, max);
        let hi = slider.snap(initial_high).clamp(lo, max);
        slider.low = lo;
        slider.high = hi;
        slider
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn with_min_gap(mut self, min_gap: f64) -> Self {
        self.min_gap = min_gap.max(0.0).min(self.max - self.min);
        if self.high - self.low < self.min_gap {
            self.high = (self.low + self.min_gap).min(self.max);
            self.low = (self.high - self.min_gap).max(self.min);
        }
        self
    }

    pub const fn low_id(&self) -> NodeId {
        self.low_id
    }

    pub const fn high_id(&self) -> NodeId {
        self.high_id
    }

    pub const fn low(&self) -> f64 {
        self.low
    }

    pub const fn high(&self) -> f64 {
        self.high
    }

    pub const fn orientation(&self) -> Orientation {
        self.orientation
    }

    pub const fn focused_thumb(&self) -> Option<RangeThumb> {
        self.focused
    }

    pub fn fractions(&self) -> (f64, f64) {
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON {
            (0.0, 1.0)
        } else {
            (
                ((self.low - self.min) / span).clamp(0.0, 1.0),
                ((self.high - self.min) / span).clamp(0.0, 1.0),
            )
        }
    }

    fn snap(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        let steps = ((clamped - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    fn thumb_id(&self, thumb: RangeThumb) -> NodeId {
        match thumb {
            RangeThumb::Low => self.low_id,
            RangeThumb::High => self.high_id,
        }
    }

    pub fn set_focused(&mut self, thumb: Option<RangeThumb>) -> Vec<Effect> {
        if self.focused == thumb {
            return Vec::new();
        }
        self.focused = thumb;
        match thumb {
            Some(t) => vec![Effect::SetFocus(self.thumb_id(t)), Effect::RequestRedraw],
            None => vec![Effect::ClearFocus, Effect::RequestRedraw],
        }
    }

    fn set_thumb_value(&mut self, thumb: RangeThumb, raw: f64) -> Vec<Effect> {
        let snapped = self.snap(raw);
        match thumb {
            RangeThumb::Low => {
                let next = snapped.clamp(self.min, (self.high - self.min_gap).max(self.min));
                if (self.low - next).abs() < f64::EPSILON {
                    return Vec::new();
                }
                self.low = next;
                vec![
                    Effect::ValueChanged {
                        target: self.low_id,
                        value: next,
                    },
                    Effect::RequestRedraw,
                ]
            }
            RangeThumb::High => {
                let next = snapped.clamp((self.low + self.min_gap).min(self.max), self.max);
                if (self.high - next).abs() < f64::EPSILON {
                    return Vec::new();
                }
                self.high = next;
                vec![
                    Effect::ValueChanged {
                        target: self.high_id,
                        value: next,
                    },
                    Effect::RequestRedraw,
                ]
            }
        }
    }

    fn value_from_point(&self, point: Point, track_rect: Rect) -> f64 {
        let ratio = match self.orientation {
            Orientation::Horizontal => {
                if track_rect.width <= 0.0 {
                    return self.low;
                }
                ((point.x - track_rect.x) / track_rect.width).clamp(0.0, 1.0)
            }
            Orientation::Vertical => {
                // Trục dọc: đáy là min, đỉnh là max (chuẩn Slider dọc!).
                if track_rect.height <= 0.0 {
                    return self.low;
                }
                (1.0 - (point.y - track_rect.y) / track_rect.height).clamp(0.0, 1.0)
            }
        };
        self.min + ratio * (self.max - self.min)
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

    pub fn handle_event(&mut self, event: &InputEvent, track_rect: Rect) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                let picked = if *target == Some(self.low_id) {
                    Some(RangeThumb::Low)
                } else if *target == Some(self.high_id) {
                    Some(RangeThumb::High)
                } else if track_rect.contains(*position) {
                    let v = self.value_from_point(*position, track_rect);
                    Some(self.nearest_thumb(v))
                } else {
                    None
                };

                if let Some(thumb) = picked {
                    let id = self.thumb_id(thumb);
                    self.dragging = Some(thumb);
                    let mut eff = self.set_focused(Some(thumb));
                    eff.extend(self.drag.pointer_down(*button, id, *position));
                    let v = self.value_from_point(*position, track_rect);
                    eff.extend(self.set_thumb_value(thumb, v));
                    eff
                } else {
                    self.set_focused(None)
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                if let Some(thumb) = self.dragging
                    && self.drag.pointer_move(*position).is_some()
                {
                    let v = self.value_from_point(*position, track_rect);
                    return self.set_thumb_value(thumb, v);
                }
                Vec::new()
            }
            InputEvent::PointerUp { button, .. } => {
                self.dragging = None;
                self.drag.pointer_up(*button)
            }
            InputEvent::KeyDown { key, .. } => {
                let Some(thumb) = self.focused else {
                    return Vec::new();
                };
                let cur = match thumb {
                    RangeThumb::Low => self.low,
                    RangeThumb::High => self.high,
                };
                let page = self.step * 10.0;
                match key {
                    Key::ArrowRight | Key::ArrowUp => self.set_thumb_value(thumb, cur + self.step),
                    Key::ArrowLeft | Key::ArrowDown => self.set_thumb_value(thumb, cur - self.step),
                    Key::PageUp => self.set_thumb_value(thumb, cur + page),
                    Key::PageDown => self.set_thumb_value(thumb, cur - page),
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
                let cur = match thumb {
                    RangeThumb::Low => self.low,
                    RangeThumb::High => self.high,
                };
                match *action {
                    SemanticAction::Focus => self.set_focused(Some(thumb)),
                    SemanticAction::Increment => self.set_thumb_value(thumb, cur + self.step),
                    SemanticAction::Decrement => self.set_thumb_value(thumb, cur - self.step),
                    SemanticAction::SetValue(v) => self.set_thumb_value(thumb, v),
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => {
                self.dragging = None;
                self.drag.cancel()
            }
            _ => Vec::new(),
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
        let low_max = (self.high - self.min_gap).max(self.min);
        let high_min = (self.low + self.min_gap).min(self.max);
        [
            SemanticsNode::new(self.low_id, Role::Slider, low_label)
                .with_bounds(low_bounds)
                .with_orientation(self.orientation)
                .with_numeric(self.low, self.min, low_max, self.step),
            SemanticsNode::new(self.high_id, Role::Slider, high_label)
                .with_bounds(high_bounds)
                .with_orientation(self.orientation)
                .with_numeric(self.high, high_min, self.max, self.step),
        ]
    }
}
