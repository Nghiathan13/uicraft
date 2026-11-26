//! Behavior `HsvColor` & `Color2D`: Mô hình màu HSV ↔ RGB / HEX thuần toán học (0 dependencies)
//! và vùng chọn màu 2 chiều (Saturation × Value) hỗ trợ kéo chuột (Pointer Capture) lẫn phím mũi tên.
//!
//! Spec: W3C CSS Color Module Level 4 + React Aria Color (`HsvColor`, RGB, HEX, HSL)

use crate::{DragBehavior, Effect, Key, NodeId, Point, PointerButton, Rect};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HsvColor {
    /// Hue: `0.0..=360.0`
    pub h: f64,
    /// Saturation: `0.0..=1.0`
    pub s: f64,
    /// Value (Brightness): `0.0..=1.0`
    pub v: f64,
    /// Alpha: `0.0..=1.0`
    pub a: f64,
}

impl HsvColor {
    pub fn new(h: f64, s: f64, v: f64, a: f64) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    pub fn to_rgb8(self) -> (u8, u8, u8) {
        let c = self.v * self.s;
        let h_prime = (self.h.rem_euclid(360.0)) / 60.0;
        let x = c * (1.0 - (h_prime % 2.0 - 1.0).abs());
        let (r1, g1, b1) = match h_prime as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = self.v - c;
        (
            ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }

    pub fn to_hex(self) -> String {
        let (r, g, b) = self.to_rgb8();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

#[derive(Debug, Clone)]
pub struct Color2D {
    area_id: NodeId,
    color: HsvColor,
    step: f64,
    drag: DragBehavior,
}

impl Color2D {
    pub fn new(area_id: NodeId, initial: HsvColor) -> Self {
        Self {
            area_id,
            color: initial,
            step: 0.05,
            drag: DragBehavior::new(),
        }
    }

    pub fn color(&self) -> HsvColor {
        self.color
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn set_hue(&mut self, h: f64) -> Vec<Effect> {
        let next = h.clamp(0.0, 360.0);
        if (self.color.h - next).abs() < f64::EPSILON {
            return Vec::new();
        }
        self.color.h = next;
        vec![Effect::RequestRedraw]
    }

    pub fn set_alpha(&mut self, a: f64) -> Vec<Effect> {
        let next = a.clamp(0.0, 1.0);
        if (self.color.a - next).abs() < f64::EPSILON {
            return Vec::new();
        }
        self.color.a = next;
        vec![Effect::RequestRedraw]
    }

    pub fn pointer_down(
        &mut self,
        button: PointerButton,
        position: Point,
        area_rect: Rect,
    ) -> Vec<Effect> {
        let effects = self.drag.pointer_down(button, self.area_id, position);
        if !effects.is_empty() {
            self.update_from_point(position, area_rect);
        }
        effects
    }

    pub fn pointer_move(&mut self, position: Point, area_rect: Rect) -> Vec<Effect> {
        if self.drag.pointer_move(position).is_some() {
            self.update_from_point(position, area_rect);
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    pub fn pointer_up(&mut self, button: PointerButton) -> Vec<Effect> {
        self.drag.pointer_up(button)
    }

    pub fn cancel(&mut self) -> Vec<Effect> {
        self.drag.cancel()
    }

    pub fn handle_key_down(&mut self, key: &Key, large: bool) -> Vec<Effect> {
        let d = if large { self.step * 2.0 } else { self.step };
        let prev = (self.color.s, self.color.v);
        match key {
            Key::ArrowRight => self.color.s = (self.color.s + d).clamp(0.0, 1.0),
            Key::ArrowLeft => self.color.s = (self.color.s - d).clamp(0.0, 1.0),
            Key::ArrowUp => self.color.v = (self.color.v + d).clamp(0.0, 1.0),
            Key::ArrowDown => self.color.v = (self.color.v - d).clamp(0.0, 1.0),
            _ => return Vec::new(),
        }
        if (self.color.s, self.color.v) != prev {
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    fn update_from_point(&mut self, point: Point, rect: Rect) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        self.color.s = ((point.x - rect.x) / rect.width).clamp(0.0, 1.0);
        // Trục Y màn hình hướng xuống dưới -> phía trên cùng là Brightness = 1.0, đáy là 0.0.
        self.color.v = (1.0 - (point.y - rect.y) / rect.height).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_hsv_to_rgb_and_hex_accurately() {
        assert_eq!(HsvColor::new(0.0, 1.0, 1.0, 1.0).to_hex(), "#FF0000");
        assert_eq!(HsvColor::new(120.0, 1.0, 1.0, 1.0).to_hex(), "#00FF00");
        assert_eq!(HsvColor::new(240.0, 1.0, 1.0, 1.0).to_hex(), "#0000FF");
        assert_eq!(HsvColor::new(0.0, 0.0, 1.0, 1.0).to_hex(), "#FFFFFF");
        assert_eq!(HsvColor::new(0.0, 0.0, 0.0, 1.0).to_hex(), "#000000");
    }

    #[test]
    fn color_2d_drags_and_steps_with_keyboard() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let mut c = Color2D::new(NodeId(1), HsvColor::new(210.0, 0.5, 0.5, 1.0));
        c.pointer_down(PointerButton::Primary, Point { x: 200.0, y: 0.0 }, area);
        assert_eq!(c.color().s, 1.0);
        assert_eq!(c.color().v, 1.0);
        c.pointer_up(PointerButton::Primary);

        c.handle_key_down(&Key::ArrowDown, true); // -0.10
        assert!((c.color().v - 0.9).abs() < 0.001);
    }
}
