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
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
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
        if span.abs() < f64::EPSILON {
            Some(1.0)
        } else {
            Some(((v - self.min) / span).clamp(0.0, 1.0))
        }
    }

    pub fn set_value(&mut self, value: Option<f64>) -> Vec<Effect> {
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
        let mut node =
            SemanticsNode::new(self.id, Role::ProgressIndicator, label).with_bounds(bounds);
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
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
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
        self.low = low.map(|v| v.clamp(self.min, self.max));
        self.high = high.map(|v| v.clamp(self.min, self.max));
        self.optimum = optimum.map(|v| v.clamp(self.min, self.max));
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
        let span = self.max - self.min;
        if span.abs() < f64::EPSILON {
            1.0
        } else {
            ((self.value - self.min) / span).clamp(0.0, 1.0)
        }
    }

    pub fn set_value(&mut self, next: f64) -> Vec<Effect> {
        let clamped = next.clamp(self.min, self.max);
        if (self.value - clamped).abs() < f64::EPSILON {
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
        let opt = self.optimum.unwrap_or((self.min + self.max) * 0.5);

        let region = |v: f64| -> i8 {
            if v < low {
                0
            } else if v > high {
                2
            } else {
                1
            }
        };

        let diff = (region(self.value) - region(opt)).abs();
        match diff {
            0 => MeterStatus::Optimal,
            1 => MeterStatus::Suboptimal,
            _ => MeterStatus::Critical,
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
            .with_numeric(self.value, self.min, self.max, 0.0);
        if let Some(vt) = &self.value_text {
            node = node.with_value_text(vt.clone());
        }
        node
    }
}
