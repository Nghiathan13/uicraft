//! Behavior `NumberSpin`: Quản lý giá trị số với `min`, `max`, `step`, `large_step` (Shift/PageUp),
//! làm tròn tránh sai số dấu phẩy động (`0.1 + 0.2`) và phân tích chuỗi nhập tay.
//!
//! Spec: W3C WAI-ARIA APG Spinbutton + React Aria NumberField

use crate::{Effect, NodeId};

#[derive(Debug, Clone)]
pub struct NumberSpin {
    target: NodeId,
    min: f64,
    max: f64,
    step: f64,
    large_step: f64,
    precision: u32,
    value: f64,
}

impl NumberSpin {
    pub fn new(target: NodeId, min: f64, max: f64, step: f64, initial: f64) -> Self {
        let safe_step = if step > 0.0 { step } else { 1.0 };
        let mut spin = Self {
            target,
            min,
            max: max.max(min),
            step: safe_step,
            large_step: safe_step * 10.0,
            precision: infer_precision(safe_step),
            value: initial,
        };
        spin.value = spin.normalize(initial);
        spin
    }

    pub fn with_large_step(mut self, large_step: f64) -> Self {
        if large_step > 0.0 {
            self.large_step = large_step;
        }
        self
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn min(&self) -> f64 {
        self.min
    }

    pub fn max(&self) -> f64 {
        self.max
    }

    pub fn step(&self) -> f64 {
        self.step
    }

    pub fn formatted(&self) -> String {
        if self.precision == 0 {
            format!("{:.0}", self.value)
        } else {
            format!("{:.*}", self.precision as usize, self.value)
        }
    }

    pub fn increment(&mut self, large: bool) -> Vec<Effect> {
        self.increment_from(self.value, large)
    }

    pub fn decrement(&mut self, large: bool) -> Vec<Effect> {
        self.decrement_from(self.value, large)
    }

    /// Apply one increment to a draft value and emit the final value only.
    pub fn increment_from(&mut self, base: f64, large: bool) -> Vec<Effect> {
        let delta = if large { self.large_step } else { self.step };
        self.set_value(self.normalize(base) + delta)
    }

    /// Apply one decrement to a draft value and emit the final value only.
    pub fn decrement_from(&mut self, base: f64, large: bool) -> Vec<Effect> {
        let delta = if large { self.large_step } else { self.step };
        self.set_value(self.normalize(base) - delta)
    }

    pub fn set_min(&mut self) -> Vec<Effect> {
        self.set_value(self.min)
    }

    pub fn set_max(&mut self) -> Vec<Effect> {
        self.set_value(self.max)
    }

    pub fn set_value(&mut self, raw: f64) -> Vec<Effect> {
        if !raw.is_finite() {
            return Vec::new();
        }
        let next = self.normalize(raw);
        if (self.value - next).abs() < f64::EPSILON {
            return Vec::new();
        }
        self.value = next;
        vec![
            Effect::ValueChanged {
                target: self.target,
                value: next,
            },
            Effect::RequestRedraw,
        ]
    }

    /// Phân tích chuỗi người dùng nhập vào (hỗ trợ cắt khoảng trắng) và chuẩn hóa vào [min, max].
    pub fn parse_and_commit(
        &mut self,
        text: &str,
    ) -> Result<Vec<Effect>, std::num::ParseFloatError> {
        let parsed = text.trim().parse::<f64>()?;
        Ok(self.set_value(parsed))
    }

    fn normalize(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        let factor = 10_f64.powi(self.precision as i32);
        ((clamped * factor).round() / factor).clamp(self.min, self.max)
    }
}

fn infer_precision(step: f64) -> u32 {
    let s = format!("{step}");
    s.split('.')
        .nth(1)
        .map(|frac| frac.trim_end_matches('0').len() as u32)
        .unwrap_or(0)
        .min(6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoids_float_drift_and_clamps_properly() {
        let mut spin = NumberSpin::new(NodeId(1), 0.0, 2.0, 0.1, 0.1);
        spin.increment(false);
        spin.increment(false);
        assert_eq!(spin.formatted(), "0.3");

        // Large step (+1.0) -> 1.3 -> lần nữa clamp về 2.0.
        spin.increment(true);
        assert_eq!(spin.formatted(), "1.3");
        spin.increment(true);
        assert_eq!(spin.formatted(), "2.0");

        assert!(spin.parse_and_commit(" 1.25 ").is_ok());
        assert!(spin.parse_and_commit("abc").is_err());
    }
}
