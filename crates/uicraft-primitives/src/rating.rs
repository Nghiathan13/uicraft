//! Primitive `RatingGroup` (Đánh giá sao 1–5 hoặc nửa sao 0.5 chuẩn Ark UI / Zag.js):
//! - Hỗ trợ chọn bằng chuột (kèm `hover_preview` nửa sao/nguyên sao), bàn phím (`←/→/↑/↓`, `Home`/`End`, phím số `0..9`),
//!   `read_only`, `disabled`, `SemanticAction::{Increment, Decrement, SetValue}` & Auto-Semantics `Role::Slider`.
//!
//! Spec: Ark UI / Zag.js `RatingGroup`

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, Point, PointerButton, Rect, Role, SemanticAction,
    SemanticsNode,
};

#[derive(Debug, Clone)]
pub struct RatingGroup {
    id: NodeId,
    max_stars: u8,
    allow_half: bool,
    value: f64,
    hover_preview: Option<f64>,
    focused: bool,
    disabled: bool,
    read_only: bool,
}

impl RatingGroup {
    pub fn new(id: NodeId, max_stars: u8, initial: f64) -> Self {
        let max = max_stars.max(1);
        let mut s = Self {
            id,
            max_stars: max,
            allow_half: false,
            value: 0.0,
            hover_preview: None,
            focused: false,
            disabled: false,
            read_only: false,
        };
        s.value = s.snap(initial);
        s
    }

    pub fn with_allow_half(mut self, allow_half: bool) -> Self {
        self.allow_half = allow_half;
        self.value = self.snap(self.value);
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

    pub const fn max_stars(&self) -> u8 {
        self.max_stars
    }

    pub const fn step(&self) -> f64 {
        if self.allow_half { 0.5 } else { 1.0 }
    }

    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Giá trị hiển thị trực quan (ưu tiên `hover_preview` nếu chuột đang rê trên dãy sao).
    pub const fn display_value(&self) -> f64 {
        match self.hover_preview {
            Some(v) => v,
            None => self.value,
        }
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    fn snap(&self, raw: f64) -> f64 {
        let step = self.step();
        let clamped = raw.clamp(0.0, self.max_stars as f64);
        (clamped / step).round() * step
    }

    fn value_from_point(&self, pos: Point, bounds: Rect) -> f64 {
        if bounds.width <= 0.0 {
            return self.value;
        }
        let ratio = ((pos.x - bounds.x) / bounds.width).clamp(0.0, 1.0);
        let raw = ratio * self.max_stars as f64;
        let step = self.step();
        // Làm tròn lên theo bậc sao để click vào nửa đầu sao thứ 1 cho ra 0.5 (hoặc 1.0).
        let ceiled = (raw / step).ceil() * step;
        ceiled.clamp(step, self.max_stars as f64)
    }

    pub fn set_value(&mut self, next: f64) -> Vec<Effect> {
        if self.disabled || self.read_only {
            return Vec::new();
        }
        let snapped = self.snap(next);
        if (snapped - self.value).abs() < 1e-6 {
            return Vec::new();
        }
        self.value = snapped;
        vec![
            Effect::ValueChanged {
                target: self.id,
                value: snapped,
            },
            Effect::RequestRedraw,
        ]
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.disabled || self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            self.hover_preview = None;
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent, bounds: Rect) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerMoved { position, target } => {
                let next_preview = if *target == Some(self.id) && !self.read_only {
                    Some(self.value_from_point(*position, bounds))
                } else {
                    None
                };
                if next_preview != self.hover_preview {
                    self.hover_preview = next_preview;
                    vec![Effect::RequestRedraw]
                } else {
                    Vec::new()
                }
            }
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.id) {
                    let mut eff = self.set_focused(true);
                    if !self.read_only {
                        let picked = self.value_from_point(*position, bounds);
                        eff.extend(self.set_value(picked));
                    }
                    eff
                } else {
                    self.set_focused(false)
                }
            }
            InputEvent::KeyDown { key, modifiers, .. } if self.focused => match key {
                Key::ArrowRight | Key::ArrowUp => self.set_value(self.value + self.step()),
                Key::ArrowLeft | Key::ArrowDown => self.set_value(self.value - self.step()),
                Key::Home => self.set_value(0.0),
                Key::End => self.set_value(self.max_stars as f64),
                Key::Character(ch) if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                    if let Some(d) = ch.chars().next().and_then(|c| c.to_digit(10)) {
                        self.set_value(d as f64)
                    } else {
                        Vec::new()
                    }
                }
                _ => Vec::new(),
            },
            InputEvent::SemanticAction { target, action } if *target == self.id => match action {
                SemanticAction::Focus => self.set_focused(true),
                SemanticAction::Increment => self.set_value(self.value + self.step()),
                SemanticAction::Decrement => self.set_value(self.value - self.step()),
                SemanticAction::SetValue(v) => self.set_value(*v),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Slider`).
    pub fn semantics_node(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.id, Role::Slider, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_read_only(self.read_only)
            .with_numeric(self.value, 0.0, self.max_stars as f64, self.step())
            .with_value_text(format!("{} / {}", self.value, self.max_stars))
    }
}
