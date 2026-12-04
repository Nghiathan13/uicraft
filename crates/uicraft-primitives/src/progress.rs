//! Primitives `Progress` (`Role::ProgressIndicator`) & `Meter` (`Role::Meter`) chuẩn WAI-ARIA 1.2:
//! - `Progress`: hỗ trợ cả **determinate** (`Some(val)`) lẫn **indeterminate** (`None` — thanh chạy vô định).
//! - `Meter`: đo lường giá trị trong dải cố định kèm ngưỡng `low` / `high` / `optimum` chuẩn HTML `<meter>`.
//!
//! Spec: W3C WAI-ARIA 1.2 `progressbar` & APG Meter Pattern

use std::borrow::Cow;

use uicraft_behaviors::{Effect, NodeId, Rect, Role, SemanticsNode};

/// Thanh tiến trình chuẩn WAI-ARIA (`progressbar`).
#[derive(Debug, Clone)]
pub struct Progress {
    id: NodeId,
    min: f64,
    max: f64,
    /// `None` = trạng thái indeterminate (chưa biết tiến độ).
    value: Option<f64>,
    value_text: Option<String>,
}

impl Progress {
    pub fn determinate(id: NodeId, min: f64, max: f64, initial: f64) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() {
            (min, max)
        } else {
            (0.0, 100.0)
        };
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        let initial = if initial.is_nan() { min } else { initial };
        Self {
            id,
            min,
            max,
            value: Some(initial.clamp(min, max)),
            value_text: None,
        }
    }

    pub fn indeterminate(id: NodeId) -> Self {
        Self {
            id,
            min: 0.0,
            max: 100.0,
            value: None,
            value_text: None,
        }
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn value(&self) -> Option<f64> {
        self.value
    }

    pub const fn is_indeterminate(&self) -> bool {
        self.value.is_none()
    }

    /// Tỷ lệ `0.0..=1.0` khi ở chế độ determinate (`None` khi indeterminate).
    pub fn fraction(&self) -> Option<f64> {
        let v = self.value?;
        let span = self.max - self.min;
        if span == 0.0 {
            return Some(1.0);
        }
        let fraction = if span.is_finite() {
            (v - self.min) / span
        } else {
            (v * 0.5 - self.min * 0.5) / (self.max * 0.5 - self.min * 0.5)
        };
        Some(fraction.clamp(0.0, 1.0))
    }

    pub fn set_value(&mut self, value: Option<f64>) -> Vec<Effect> {
        if value.is_some_and(f64::is_nan) {
            return Vec::new();
        }
        let next = value.map(|v| v.clamp(self.min, self.max));
        if self.value == next {
            return Vec::new();
        }
        self.value = next;
        let mut eff = vec![Effect::RequestRedraw];
        if let Some(v) = next {
            eff.push(Effect::ValueChanged {
                target: self.id,
                value: v,
            });
        }
        eff
    }

    pub fn with_value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::ProgressIndicator`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(self.id, Role::ProgressIndicator, label)
            .with_bounds(bounds)
            .with_read_only(true);
        if let Some(v) = self.value {
            node = node.with_numeric(v, self.min, self.max, 0.0);
        }
        if let Some(vt) = &self.value_text {
            node = node.with_value_text(vt.clone());
        } else if let Some(frac) = self.fraction() {
            node = node.with_value_text(format!("{}%", (frac * 100.0).round() as u32));
        }
        node
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    #[test]
    fn progress_never_exposes_nonfinite_values_and_omits_indeterminate_value() {
        let id = NodeId(1);
        let mut progress = Progress::determinate(id, f64::NAN, f64::INFINITY, f64::NAN);
        let semantics = progress.semantics_node("Model export", Rect::default());
        assert_eq!(semantics.role, Role::ProgressIndicator);
        assert!(semantics.read_only);
        assert_eq!(semantics.value, Some(0.0));
        assert_eq!(semantics.range.unwrap().max, 100.0);
        assert!(progress.set_value(Some(f64::NAN)).is_empty());
        progress.set_value(Some(f64::INFINITY));
        assert_eq!(progress.value(), Some(100.0));
        let tiny = Progress::determinate(id, 0.0, f64::EPSILON / 2.0, f64::EPSILON / 4.0);
        assert_eq!(tiny.fraction(), Some(0.5));
        let wide = Progress::determinate(id, -f64::MAX, f64::MAX, 0.0);
        assert_eq!(wide.fraction(), Some(0.5));

        progress.set_value(None);
        let indeterminate = progress.semantics_node("Model export", Rect::default());
        assert!(indeterminate.value.is_none());
        assert!(indeterminate.range.is_none());
        assert!(indeterminate.value_text.is_none());
        assert_eq!(progress.fraction(), None);
    }
}

/// Phân vùng sức khỏe của chỉ số [`Meter`] theo đặc tả HTML `<meter>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterStatus {
    /// Nằm trong vùng tối ưu (xanh).
    Optimal,
    /// Nằm ở vùng trung gian (vàng/cam).
    Suboptimal,
    /// Nằm ở vùng kém nhất xa `optimum` nhất (đỏ).
    Critical,
}

/// Thước đo chuẩn WAI-ARIA (`Role::Meter`, luôn có `value` & `range` hợp lệ).
#[derive(Debug, Clone)]
pub struct Meter {
    id: NodeId,
    min: f64,
    max: f64,
    value: f64,
    low: Option<f64>,
    high: Option<f64>,
    optimum: Option<f64>,
    value_text: Option<String>,
}

impl Meter {
    pub fn new(id: NodeId, min: f64, max: f64, initial: f64) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() && min != max {
            (min.min(max), min.max(max))
        } else {
            (0.0, 1.0)
        };
        let initial = if initial.is_nan() { min } else { initial };
        Self {
            id,
            min,
            max,
            value: initial.clamp(min, max),
            low: None,
            high: None,
            optimum: None,
            value_text: None,
        }
    }

    pub fn with_thresholds(
        mut self,
        low: Option<f64>,
        high: Option<f64>,
        optimum: Option<f64>,
    ) -> Self {
        self.low = low
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(self.min, self.max));
        self.high = high
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(self.low.unwrap_or(self.min), self.max));
        self.optimum = optimum
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(self.min, self.max));
        self
    }

    pub fn with_value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    pub const fn id(&self) -> NodeId {
        self.id
    }

    pub const fn value(&self) -> f64 {
        self.value
    }

    pub fn fraction(&self) -> f64 {
        self.fraction_for(self.value)
    }

    pub fn threshold_fractions(&self) -> [Option<f64>; 2] {
        [self.low, self.high].map(|value| value.map(|v| self.fraction_for(v)))
    }

    fn fraction_for(&self, value: f64) -> f64 {
        let span = self.max - self.min;
        if span.is_finite() {
            (value - self.min) / span
        } else {
            (value * 0.5 - self.min * 0.5) / (self.max * 0.5 - self.min * 0.5)
        }
    }

    pub fn set_value(&mut self, next: f64) -> Vec<Effect> {
        if next.is_nan() {
            return Vec::new();
        }
        let clamped = next.clamp(self.min, self.max);
        if self.value == clamped {
            return Vec::new();
        }
        self.value = clamped;
        vec![
            Effect::ValueChanged {
                target: self.id,
                value: clamped,
            },
            Effect::RequestRedraw,
        ]
    }

    /// Phân loại trạng thái `Optimal` / `Suboptimal` / `Critical` theo đúng thuật toán HTML `<meter>`.
    pub fn status(&self) -> MeterStatus {
        let low = self.low.unwrap_or(self.min);
        let high = self.high.unwrap_or(self.max);
        let opt = self.optimum.unwrap_or_else(|| self.min.midpoint(self.max));
        let value = self.value;
        if opt < low {
            if value <= low {
                MeterStatus::Optimal
            } else if value <= high {
                MeterStatus::Suboptimal
            } else {
                MeterStatus::Critical
            }
        } else if opt > high {
            if value >= high {
                MeterStatus::Optimal
            } else if value >= low {
                MeterStatus::Suboptimal
            } else {
                MeterStatus::Critical
            }
        } else if (low..=high).contains(&value) {
            MeterStatus::Optimal
        } else {
            MeterStatus::Suboptimal
        }
    }

    /// Xuất `SemanticsNode` chuẩn WAI-ARIA 1.2 (`Role::Meter`, luôn đầy đủ `value` & `range`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        let mut node = SemanticsNode::new(self.id, Role::Meter, label)
            .with_bounds(bounds)
            .with_read_only(true)
            .with_numeric(self.value, self.min, self.max, 0.0);
        if let Some(vt) = &self.value_text {
            node = node.with_value_text(vt.clone());
        }
        node
    }
}

#[cfg(test)]
mod meter_tests {
    use super::*;

    #[test]
    fn meter_keeps_finite_range_and_classifies_both_threshold_boundaries() {
        let id = NodeId(1);
        let mut meter =
            Meter::new(id, 0.0, 8.0, 4.0).with_thresholds(Some(4.0), Some(7.0), Some(0.0));
        assert_eq!(meter.threshold_fractions(), [Some(0.5), Some(0.875)]);
        assert_eq!(meter.status(), MeterStatus::Optimal);
        meter.set_value(7.0);
        assert_eq!(meter.status(), MeterStatus::Suboptimal);
        meter.set_value(8.0);
        assert_eq!(meter.status(), MeterStatus::Critical);

        let mut higher_is_better =
            Meter::new(id, 0.0, 8.0, 7.0).with_thresholds(Some(4.0), Some(7.0), Some(8.0));
        assert_eq!(higher_is_better.status(), MeterStatus::Optimal);
        higher_is_better.set_value(4.0);
        assert_eq!(higher_is_better.status(), MeterStatus::Suboptimal);

        let normalized = meter.with_thresholds(Some(7.0), Some(4.0), Some(f64::NAN));
        assert_eq!(normalized.threshold_fractions(), [Some(0.875), Some(0.875)]);
        let mut invalid = Meter::new(id, f64::NAN, f64::INFINITY, f64::NAN);
        assert!(invalid.set_value(f64::NAN).is_empty());
        let node = invalid.semantics_node("Storage usage", Rect::default());
        assert!(node.read_only);
        assert_eq!(node.value, Some(0.0));
        let range = node.range.unwrap();
        assert!(range.min.is_finite() && range.max.is_finite() && range.min < range.max);
        assert_eq!(Meter::new(id, -f64::MAX, f64::MAX, 0.0).fraction(), 0.5);
    }
}
