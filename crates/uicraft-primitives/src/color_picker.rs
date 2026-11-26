//! Primitive `ColorPicker`: Ghép `Color2D` (vùng 2D Saturation × Value) + `Slider` (Hue `0..360`)
//! + `Slider` (Alpha `0..100`) thành bộ chọn màu hoàn chỉnh không style.
//!
//! Spec: React Aria Color + W3C CSS Color Module Level 4

use uicraft_behaviors::{
    Color2D, Effect, HsvColor, InputEvent, Modifiers, NodeId, PointerButton, Rect,
};

use crate::Slider;

#[derive(Debug, Clone)]
pub struct ColorPicker {
    area_id: NodeId,
    area: Color2D,
    hue: Slider,
    alpha: Slider,
    area_focused: bool,
}

impl ColorPicker {
    pub fn new(
        area_id: NodeId,
        hue_slider_id: NodeId,
        alpha_slider_id: NodeId,
        initial: HsvColor,
    ) -> Self {
        Self {
            area_id,
            area: Color2D::new(area_id, initial),
            hue: Slider::new(hue_slider_id, 0.0, 360.0, 1.0, initial.h),
            alpha: Slider::new(alpha_slider_id, 0.0, 100.0, 1.0, initial.a * 100.0),
            area_focused: false,
        }
    }

    pub fn color(&self) -> HsvColor {
        self.area.color()
    }

    pub fn rgb8(&self) -> (u8, u8, u8) {
        self.area.color().to_rgb8()
    }

    pub fn hex(&self) -> String {
        self.area.color().to_hex()
    }

    /// Trả về tọa độ màu **HSL** `(h: 0..360, s: 0..=1, l: 0..=1)` chuẩn CSS Color 4.
    pub fn hsl(&self) -> (f64, f64, f64) {
        self.area.color().to_hsl()
    }

    /// Đặt màu mới đồng bộ trọn vẹn vùng 2D, thanh trượt Hue và thanh trượt Alpha.
    pub fn set_color(&mut self, color: HsvColor) -> Vec<Effect> {
        let mut effects = self.area.set_color(color);
        effects.extend(self.hue.set_value(color.h));
        effects.extend(self.alpha.set_value(color.a * 100.0));
        effects
    }

    /// Phân tích chuỗi `#RGB` / `#RGBA` / `#RRGGBB` / `#RRGGBBAA` và cập nhật màu hiện tại.
    pub fn set_from_hex(&mut self, hex: &str) -> Option<Vec<Effect>> {
        let parsed = HsvColor::from_hex(hex)?;
        Some(self.set_color(parsed))
    }

    pub fn hue_slider(&self) -> &Slider {
        &self.hue
    }

    pub fn alpha_slider(&self) -> &Slider {
        &self.alpha
    }

    pub fn handle_event(
        &mut self,
        event: &InputEvent,
        area_rect: Rect,
        hue_rect: Rect,
        alpha_rect: Rect,
    ) -> Vec<Effect> {
        // Hỗ trợ dán trực tiếp mã màu `#RGB` / `#RRGGBB` / `#RRGGBBAA` khi bất kỳ phần nào của ColorPicker đang focus.
        if let InputEvent::ClipboardPaste(text) = event {
            if (self.area_focused || self.hue.is_focused() || self.alpha.is_focused())
                && let Some(mut eff) = self.set_from_hex(text)
            {
                eff.push(Effect::TextChanged {
                    target: self.area_id,
                    text: self.hex(),
                });
                eff.push(Effect::RequestRedraw);
                return eff;
            }
            return Vec::new();
        }

        let mut effects = Vec::new();

        // 1. Vùng chọn màu 2D (Saturation x Value).
        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.area_id) {
                    self.area_focused = true;
                    effects.push(Effect::SetFocus(self.area_id));
                    effects.extend(self.area.pointer_down(*button, *position, area_rect));
                } else {
                    self.area_focused = false;
                }
            }
            InputEvent::PointerMoved { position, .. } => {
                effects.extend(self.area.pointer_move(*position, area_rect));
            }
            InputEvent::PointerUp { button, .. } => {
                effects.extend(self.area.pointer_up(*button));
            }
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers { shift, .. },
                ..
            } if self.area_focused => {
                effects.extend(self.area.handle_key_down(key, *shift));
            }
            InputEvent::WindowFocused(false) => {
                effects.extend(self.area.cancel());
            }
            _ => {}
        }

        // 2. Thanh trượt Hue & Alpha (tự đồng bộ vào HsvColor).
        effects.extend(self.hue.handle_event(event, hue_rect));
        effects.extend(self.area.set_hue(self.hue.value()));

        effects.extend(self.alpha.handle_event(event, alpha_rect));
        effects.extend(self.area.set_alpha(self.alpha.value() / 100.0));

        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Point;

    #[test]
    fn color_picker_combines_2d_area_hue_and_alpha_sliders() {
        let area_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let hue_rect = Rect {
            x: 0.0,
            y: 210.0,
            width: 360.0,
            height: 20.0,
        };
        let alpha_rect = Rect {
            x: 0.0,
            y: 240.0,
            width: 100.0,
            height: 20.0,
        };

        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(0.0, 1.0, 1.0, 1.0),
        );
        assert_eq!(cp.hex(), "#FF0000");

        // Kéo thanh Hue sang x=120 (120 độ = xanh lá thuần #00FF00!).
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 120.0, y: 220.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(2)),
            },
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert_eq!(cp.hex(), "#00FF00");

        // Kéo thanh Alpha xuống 50%.
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 50.0, y: 250.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(3)),
            },
            area_rect,
            hue_rect,
            alpha_rect,
        );
        assert!((cp.color().a - 0.5).abs() < 0.01);
    }

    #[test]
    fn color_picker_supports_hsl_and_clipboard_hex_paste() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let mut cp = ColorPicker::new(
            NodeId(1),
            NodeId(2),
            NodeId(3),
            HsvColor::new(0.0, 1.0, 1.0, 1.0),
        );
        // Chưa focus -> bỏ qua paste.
        assert!(
            cp.handle_event(&InputEvent::ClipboardPaste("#00FF00".into()), r, r, r)
                .is_empty()
        );
        assert_eq!(cp.hex(), "#FF0000");

        // Focus vào vùng 2D rồi dán #3B82F6 -> đồng bộ màu, HSL và sliders!
        cp.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 100.0, y: 100.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            r,
            r,
            r,
        );
        let eff = cp.handle_event(&InputEvent::ClipboardPaste(" #3b82f6 ".into()), r, r, r);
        assert_eq!(cp.hex(), "#3B82F6");
        assert!(eff.contains(&Effect::TextChanged {
            target: NodeId(1),
            text: "#3B82F6".into(),
        }));
        let (h, s, l) = cp.hsl();
        assert!((h - 217.2).abs() < 1.0 && s > 0.85 && l > 0.5 && l < 0.7);
        assert!((cp.hue_slider().value() - 217.0).abs() <= 1.0);

        // Dán mã rút gọn #0f88 có alpha -> cập nhật alpha slider ~53%.
        let _ = cp.handle_event(&InputEvent::ClipboardPaste("#0f88".into()), r, r, r);
        assert_eq!(cp.hex(), "#00FF88");
        assert!((cp.alpha_slider().value() - 53.0).abs() <= 1.0);
    }
}
