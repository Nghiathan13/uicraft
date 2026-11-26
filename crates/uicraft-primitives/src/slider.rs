//! Primitive `Slider`: Ghép `DragBehavior` + điều hướng bàn phím (`←/→/↑/↓/Home/End`).
//! Sử dụng Pointer Capture để kéo mượt kể cả khi con trỏ chuột rời khỏi thanh trượt.
//!
//! Spec: W3C WAI-ARIA APG Slider Pattern

use uicraft_behaviors::{
    DragBehavior, Effect, InputEvent, Key, NodeId, Point, PointerButton, Rect,
};

#[derive(Debug, Clone)]
pub struct Slider {
    id: NodeId,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    value: f64,
    focused: bool,
    drag: DragBehavior,
}

impl Slider {
    pub fn new(id: NodeId, min: f64, max: f64, step: f64, initial: f64) -> Self {
        let mut slider = Self {
            id,
            min,
            max,
            step: step.max(0.0001),
            value: initial,
            focused: false,
            drag: DragBehavior::new(),
        };
        slider.value = slider.clamp_and_snap(initial);
        slider
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// Tỷ lệ `0.0..=1.0` dùng để Adapter vẽ phần thanh đã kéo và vị trí nút tròn (thumb).
    pub fn fraction(&self) -> f64 {
        if (self.max - self.min).abs() < f64::EPSILON {
            0.0
        } else {
            ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        }
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    pub fn set_focused(&mut self, focused: bool) -> Vec<Effect> {
        if self.focused == focused {
            return Vec::new();
        }
        self.focused = focused;
        if focused {
            vec![Effect::SetFocus(self.id), Effect::RequestRedraw]
        } else {
            vec![Effect::ClearFocus, Effect::RequestRedraw]
        }
    }

    fn clamp_and_snap(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        let steps = ((clamped - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    pub(crate) fn set_value(&mut self, next: f64) -> Vec<Effect> {
        let snapped = self.clamp_and_snap(next);
        if (self.value - snapped).abs() < f64::EPSILON {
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

    fn value_from_point(&self, point: Point, track_rect: Rect) -> f64 {
        if track_rect.width <= 0.0 {
            return self.value;
        }
        let ratio = ((point.x - track_rect.x) / track_rect.width).clamp(0.0, 1.0);
        self.min + ratio * (self.max - self.min)
    }

    /// Xử lý sự kiện (nhận thêm `track_rect` từ Taffy để quy đổi tọa độ chuột sang giá trị số).
    pub fn handle_event(&mut self, event: &InputEvent, track_rect: Rect) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown {
                position,
                button,
                target,
            } if *button == PointerButton::Primary => {
                if *target == Some(self.id) {
                    let mut effects = self.set_focused(true);
                    effects.extend(self.drag.pointer_down(*button, self.id, *position));
                    let next = self.value_from_point(*position, track_rect);
                    effects.extend(self.set_value(next));
                    effects
                } else {
                    self.set_focused(false)
                }
            }

            InputEvent::PointerMoved { position, .. } => {
                if self.drag.pointer_move(*position).is_some() {
                    let next = self.value_from_point(*position, track_rect);
                    self.set_value(next)
                } else {
                    Vec::new()
                }
            }

            InputEvent::PointerUp { button, .. } => self.drag.pointer_up(*button),

            InputEvent::KeyDown { key, .. } if self.focused => {
                let large_step = ((self.max - self.min) / 10.0).max(self.step);
                match key {
                    Key::ArrowRight | Key::ArrowUp => self.set_value(self.value + self.step),
                    Key::ArrowLeft | Key::ArrowDown => self.set_value(self.value - self.step),
                    Key::PageUp => self.set_value(self.value + large_step),
                    Key::PageDown => self.set_value(self.value - large_step),
                    Key::Home => self.set_value(self.min),
                    Key::End => self.set_value(self.max),
                    _ => Vec::new(),
                }
            }

            InputEvent::WindowFocused(false) => self.drag.cancel(),

            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::Modifiers;

    #[test]
    fn slider_drags_outside_vertical_bounds_with_pointer_capture() {
        let track = Rect {
            x: 100.0,
            y: 200.0,
            width: 200.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 5.0, 20.0);

        // Bấm giữa thanh trượt (x=200 -> 50%).
        let down = slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 210.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );
        assert!(down.contains(&Effect::CapturePointer(NodeId(1))));
        assert_eq!(slider.value(), 50.0);

        // Rê chuột ra tận y=500 (ngoài track rất xa) và x=250 (75%) -> vẫn kéo mượt!
        let moved = slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 250.0, y: 500.0 },
                target: Some(NodeId(1)),
            },
            track,
        );
        assert!(moved.contains(&Effect::ValueChanged {
            target: NodeId(1),
            value: 75.0
        }));

        // Thả chuột -> nhả pointer capture.
        let up = slider.handle_event(
            &InputEvent::PointerUp {
                position: Point { x: 250.0, y: 500.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );
        assert!(up.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(!slider.is_dragging());
    }

    #[test]
    fn slider_supports_keyboard_stepping() {
        let track = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 10.0, 50.0);
        slider.set_focused(true);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::ArrowRight,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 60.0);

        slider.handle_event(
            &InputEvent::KeyDown {
                key: Key::Home,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            track,
        );
        assert_eq!(slider.value(), 0.0);
    }

    #[test]
    fn slider_clamps_out_of_range_drag_and_releases_on_window_blur() {
        let track = Rect {
            x: 100.0,
            y: 50.0,
            width: 200.0,
            height: 20.0,
        };
        let mut slider = Slider::new(NodeId(1), 0.0, 100.0, 1.0, 50.0);
        slider.handle_event(
            &InputEvent::PointerDown {
                position: Point { x: 200.0, y: 60.0 },
                button: PointerButton::Primary,
                target: Some(NodeId(1)),
            },
            track,
        );

        // Kéo vượt xa bên phải -> clamp về 100.0.
        slider.handle_event(
            &InputEvent::PointerMoved {
                position: Point { x: 999.0, y: 60.0 },
                target: Some(NodeId(1)),
            },
            track,
        );
        assert_eq!(slider.value(), 100.0);

        // Mất focus cửa sổ giữa lúc kéo -> tự nhả ReleasePointer.
        let blur = slider.handle_event(&InputEvent::WindowFocused(false), track);
        assert!(blur.contains(&Effect::ReleasePointer(NodeId(1))));
        assert!(!slider.is_dragging());
    }
}
