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

    /// Chuyển từ RGB 8-bit (`0..=255`) + alpha (`0.0..=1.0`) sang [`HsvColor`] (CSS Color 4).
    pub fn from_rgb8(r: u8, g: u8, b: u8, a: f64) -> Self {
        let rf = f64::from(r) / 255.0;
        let gf = f64::from(g) / 255.0;
        let bf = f64::from(b) / 255.0;
        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let delta = max - min;

        let h = if delta <= f64::EPSILON {
            0.0
        } else if (max - rf).abs() <= f64::EPSILON {
            60.0 * (((gf - bf) / delta).rem_euclid(6.0))
        } else if (max - gf).abs() <= f64::EPSILON {
            60.0 * (((bf - rf) / delta) + 2.0)
        } else {
            60.0 * (((rf - gf) / delta) + 4.0)
        };
        let s = if max <= f64::EPSILON {
            0.0
        } else {
            delta / max
        };
        Self::new(h, s, max, a)
    }

    /// Phân tích chuỗi màu HEX chuẩn CSS Color 4: `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`
    /// (không phân biệt hoa/thường, cho phép bỏ `#` và tự cắt khoảng trắng hai đầu).
    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        let bytes = s.as_bytes();
        let hex_nibble = |b: u8| -> Option<u8> {
            match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            }
        };
        let hex_byte =
            |hi: u8, lo: u8| -> Option<u8> { Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?) };
        match bytes.len() {
            3 => {
                let r = hex_byte(bytes[0], bytes[0])?;
                let g = hex_byte(bytes[1], bytes[1])?;
                let b = hex_byte(bytes[2], bytes[2])?;
                Some(Self::from_rgb8(r, g, b, 1.0))
            }
            4 => {
                let r = hex_byte(bytes[0], bytes[0])?;
                let g = hex_byte(bytes[1], bytes[1])?;
                let b = hex_byte(bytes[2], bytes[2])?;
                let a = hex_byte(bytes[3], bytes[3])?;
                Some(Self::from_rgb8(r, g, b, f64::from(a) / 255.0))
            }
            6 => {
                let r = hex_byte(bytes[0], bytes[1])?;
                let g = hex_byte(bytes[2], bytes[3])?;
                let b = hex_byte(bytes[4], bytes[5])?;
                Some(Self::from_rgb8(r, g, b, 1.0))
            }
            8 => {
                let r = hex_byte(bytes[0], bytes[1])?;
                let g = hex_byte(bytes[2], bytes[3])?;
                let b = hex_byte(bytes[4], bytes[5])?;
                let a = hex_byte(bytes[6], bytes[7])?;
                Some(Self::from_rgb8(r, g, b, f64::from(a) / 255.0))
            }
            _ => None,
        }
    }

    /// Chuyển sang mô hình **HSL** `(h: 0..360, s: 0..=1, l: 0..=1)` chuẩn W3C CSS Color 4.
    pub fn to_hsl(self) -> (f64, f64, f64) {
        let l = self.v * (1.0 - self.s * 0.5);
        let s_hsl = if l <= f64::EPSILON || (1.0 - l) <= f64::EPSILON {
            0.0
        } else {
            ((self.v - l) / l.min(1.0 - l)).clamp(0.0, 1.0)
        };
        (self.h.rem_euclid(360.0), s_hsl, l.clamp(0.0, 1.0))
    }

    /// Tạo [`HsvColor`] từ **HSL** `(h, s, l)` + `a` chuẩn W3C CSS Color 4.
    pub fn from_hsl(h: f64, s: f64, l: f64, a: f64) -> Self {
        let s = s.clamp(0.0, 1.0);
        let l = l.clamp(0.0, 1.0);
        let v = l + s * l.min(1.0 - l);
        let s_hsv = if v <= f64::EPSILON {
            0.0
        } else {
            (2.0 * (1.0 - l / v)).clamp(0.0, 1.0)
        };
        Self::new(h, s_hsv, v, a)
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

    pub const fn area_id(&self) -> NodeId {
        self.area_id
    }

    pub const fn step(&self) -> f64 {
        self.step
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

    pub fn set_color(&mut self, color: HsvColor) -> Vec<Effect> {
        if self.color == color {
            return Vec::new();
        }
        self.color = color;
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
        let large_step = self.step * 2.0;
        let prev = (self.color.s, self.color.v);
        match key {
            Key::ArrowRight => self.color.s = (self.color.s + d).clamp(0.0, 1.0),
            Key::ArrowLeft => self.color.s = (self.color.s - d).clamp(0.0, 1.0),
            Key::ArrowUp => self.color.v = (self.color.v + d).clamp(0.0, 1.0),
            Key::ArrowDown => self.color.v = (self.color.v - d).clamp(0.0, 1.0),
            Key::PageUp => self.color.v = (self.color.v + large_step).clamp(0.0, 1.0),
            Key::PageDown => self.color.v = (self.color.v - large_step).clamp(0.0, 1.0),
            Key::Home => self.color.s = 0.0,
            Key::End => self.color.s = 1.0,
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
        c.handle_key_down(&Key::PageDown, false); // -0.10
        assert!((c.color().v - 0.8).abs() < 0.001);
        c.handle_key_down(&Key::PageUp, false); // +0.10
        assert!((c.color().v - 0.9).abs() < 0.001);
        c.handle_key_down(&Key::Home, false);
        assert_eq!(c.color().s, 0.0);
        c.handle_key_down(&Key::End, false);
        assert_eq!(c.color().s, 1.0);
    }

    #[test]
    fn hsl_and_hex_css_color_4_roundtrip() {
        // Đỏ thuần HSV(0, 1, 1) <-> HSL(0, 1, 0.5)
        let red = HsvColor::new(0.0, 1.0, 1.0, 1.0);
        let (h, s, l) = red.to_hsl();
        assert!((h - 0.0).abs() < 1e-6);
        assert!((s - 1.0).abs() < 1e-6);
        assert!((l - 0.5).abs() < 1e-6);
        assert_eq!(HsvColor::from_hsl(h, s, l, 1.0).to_hex(), "#FF0000");

        // Xám trung tính -> s_hsl = 0
        let gray = HsvColor::from_hsl(180.0, 0.0, 0.5, 1.0);
        assert_eq!(gray.to_rgb8(), (128, 128, 128));

        // Parse đủ 4 định dạng HEX: #RGB, #RGBA, #RRGGBB, #RRGGBBAA
        assert_eq!(HsvColor::from_hex("#0f8").unwrap().to_hex(), "#00FF88");
        let rgba4 = HsvColor::from_hex("#f0a8").unwrap();
        assert_eq!(rgba4.to_hex(), "#FF00AA");
        assert!((rgba4.a - (0x88 as f64 / 255.0)).abs() < 1e-3);

        let hex6 = HsvColor::from_hex("  #3B82F6  ").unwrap();
        assert_eq!(hex6.to_hex(), "#3B82F6");
        let hex8 = HsvColor::from_hex("3b82f680").unwrap();
        assert_eq!(hex8.to_hex(), "#3B82F6");
        assert!((hex8.a - (128.0 / 255.0)).abs() < 1e-3);

        // Chuỗi sai định dạng -> None
        assert!(HsvColor::from_hex("#ZZZZZZ").is_none());
        assert!(HsvColor::from_hex("#12345").is_none());
    }
}
